//! The world's models: what the 3D view stands in the scene beside the
//! declared geometry (milestone 10 claim C3; the visual plan's V4). The
//! trains, the stations, the map's own buildings and the towns are placed
//! here; the rules and what they rest on are in
//! `docs/evidence/m10-assets-v1.md`.
//!
//! **Presentation only.** Nothing here is read by the simulation: a placed
//! model is not an obstacle, is not picked, is not saved and is in no
//! digest.
//!
//! - A **train** or a **station** is drawn with its type's model, as C3
//!   set.
//! - A **building** of the map is drawn with the model of its saved type
//!   when the installation has a record of that name. A type without one
//!   keeps the declared box: it is never drawn as another type, and never
//!   as a station.
//! - A **town** whose dwellings the map does not hold (the original builds
//!   them when a game starts; the map file has none) is marked by a cluster
//!   of plain authored houses, [`TownHouses`]. They say "a town is here"
//!   and nothing more: they stand for no building of the game and for no
//!   industry, and they give way to what the player builds.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use client_core::scene::{
    local_x_axis, raised_height, spans, to_fixed, vehicles_of, Beside, BridgeKind, BuildingKind,
    FootprintInput, Model, ModelInput, PlayerPathInput, SceneInput, Span, SpanPart, TerrainLayer,
    Texture, TrainInput, CELL_UNITS, FIXED_PER_UNIT, HEIGHT_FIXED_PER_UNIT, LANE,
    TEXTURE_FIXED_PER_UNIT,
};
use client_core::WorldPoint;
use engine::bridge::{self, Raised, PIECE};
use engine::session::Place;
use raster3d::Camera3;
use rt3_kit::emitters::{Emitter, Fades, PULL};
use rt3_kit::motions::Works;
use rt3_kit::three_dp::Light;

use crate::assets::{TrackArt, VehicleModel};

/// A building whose model would be smaller than this many pixels across is
/// left as its declared box, and a town's house is left out (declared).
pub const LEAST_PIXELS: f64 = 3.0;

/// A town has its own dwellings when one stands within this many world
/// units of its marker (declared: five terrain cells).
pub const TOWN_REACH: f64 = 5.0 * CELL_UNITS as f64;

/// How far below the ground at its marker a building type's model stands,
/// in world units, for the one type the shipped maps do not set on the
/// ground: every shipped `Port` is saved 70 units below it, so its piles
/// reach the sea bed (measured; the evidence).
fn sunk(building_type: &str) -> Option<f64> {
    building_type.eq_ignore_ascii_case("Port").then_some(70.0)
}

/// The models of the building types, by the saved type name in lower case.
#[derive(Debug, Clone, Default)]
pub struct BuildingModels {
    models: HashMap<String, Rc<Model>>,
    /// The station drawn for a station whose own type has no model.
    station: Option<Rc<Model>>,
    /// What the models have about them.
    fittings: Vec<(Rc<Model>, Fittings)>,
}

/// What a model has about it: where it smokes, its lamps, and its parts that move.
#[derive(Debug, Clone, Default)]
pub struct Fittings {
    /// Where water comes while a train is served.
    pub pours: Vec<Chimney>,
    pub chimneys: Vec<Chimney>,
    pub lamps: Vec<Light>,
    pub parts: Vec<Fitting>,
    /// What is built on to it when it is upgraded.
    pub later: Option<(Rc<Model>, Box<Fittings>)>,
}

/// A part of a building.
#[derive(Debug, Clone)]
pub struct Fitting {
    pub model: Rc<Model>,
    /// Its number, by which the building's works mean it, and what it turns about.
    pub part: u32,
    pub hub: [f32; 3],
    pub works: Rc<Works>,
    /// How far it turns while a train is served there, in degrees, if it does.
    pub swings: Option<[f32; 3]>,
}

/// A part that moves, of a building that stands.
#[derive(Debug, Clone)]
pub struct Working {
    thing: gpu3d::Thing,
    part: u32,
    hub: [f32; 3],
    works: Rc<Works>,
    /// How far it turns while a train is served there, in degrees, if it does.
    swings: Option<[f32; 3]>,
    /// So many minutes ahead of others, that no two buildings are at the same moment.
    ahead: f64,
}

impl Working {
    /// Where the building stands, if this part swings there.
    pub fn swings_at(&self) -> Option<WorldPoint> {
        self.swings.map(|_| [self.thing.at[0], self.thing.at[2]])
    }

    /// As it is so many minutes of the game on, or swung so far, 0 to 1, where a train is served.
    pub fn now(&self, minutes: f64, swung: f64) -> gpu3d::Part {
        let [turn, shift] = match self.swings {
            Some(turn) => [turn.map(|part| part * swung as f32), [0.0; 3]],
            None => self.works.pose(self.part, minutes + self.ahead),
        };
        gpu3d::Part {
            thing: self.thing.clone(),
            hub: self.hub,
            turn: turn.map(f32::to_radians),
            shift,
        }
    }
}

/// A place of a model that smokes, steams or sparks.
#[derive(Debug, Clone, PartialEq)]
pub struct Chimney {
    /// Across, along and up, in the model's own space.
    pub place: [f32; 3],
    pub kind: Emitter,
}

impl BuildingModels {
    pub fn new(
        models: impl IntoIterator<Item = (String, Rc<Model>)>,
        station: Option<Rc<Model>>,
    ) -> BuildingModels {
        BuildingModels {
            models: models
                .into_iter()
                .map(|(name, model)| (name.to_ascii_lowercase(), model))
                .collect(),
            station,
            fittings: Vec::new(),
        }
    }

    /// Gives models what they have about them.
    pub fn with_fittings(mut self, fittings: Vec<(Rc<Model>, Fittings)>) -> BuildingModels {
        self.fittings = fittings;
        self
    }

    /// What a model has about it.
    pub fn fittings(&self, model: &Rc<Model>) -> Option<&Fittings> {
        let mut all = self.fittings.iter();
        Some(&all.find(|(own, _)| Rc::ptr_eq(own, model))?.1)
    }

    /// The model of a saved building type: its own; for a station without
    /// one, the default station's; for any other building none, so an
    /// unknown type is never drawn as something it is not.
    pub fn of(&self, kind: BuildingKind, building_type: &str) -> Option<&Rc<Model>> {
        let own = self.models.get(&building_type.to_ascii_lowercase());
        match kind {
            BuildingKind::Station => own.or(self.station.as_ref()),
            BuildingKind::Building => own,
        }
    }

    /// Whether a type has a model of its own.
    pub fn knows(&self, building_type: &str) -> bool {
        self.models
            .contains_key(&building_type.to_ascii_lowercase())
    }
}

/// What the camera sees, to leave out what would not show.
#[derive(Debug, Clone, Copy)]
pub struct Sight {
    /// `None` for what is laid out all round a place.
    camera: Option<Camera3>,
    px_per_unit: f64,
    round: Round,
}

/// A place that things are laid out round, for a view that comes to look from
/// any side near it.
#[derive(Debug, Clone, Copy, Default)]
pub struct Round {
    pub middle: WorldPoint,
    /// The eye may be so far from the middle.
    pub within: f64,
    /// And no nearer to anything than this.
    pub nearest: f64,
    /// The focal length in pixels.
    pub focal: f64,
}

impl Round {
    /// How many pixels a thing that is a world unit wide has at the most.
    pub fn scale(&self, at: WorldPoint) -> f64 {
        let far = distance(at, self.middle) - self.within;
        self.focal / far.max(self.nearest)
    }
}

impl Sight {
    pub fn new(camera: Camera3, px_per_cell: u32) -> Sight {
        Sight {
            camera: Some(camera),
            px_per_unit: f64::from(px_per_cell) / CELL_UNITS as f64,
            round: Round::default(),
        }
    }

    /// All that shows from any side of a place.
    pub fn round(round: Round) -> Sight {
        Sight {
            camera: None,
            px_per_unit: 0.0,
            round,
        }
    }

    /// Whether anything that stands within `reach` world units of `at`, however small it is
    /// drawn and as high, may be in the frame.
    pub fn may_show(&self, at: WorldPoint, base: f64, reach: f64) -> bool {
        let Some(camera) = &self.camera else {
            return true;
        };
        let margin = reach * self.px_per_unit;
        let height = (base * HEIGHT_FIXED_PER_UNIT as f64).round() as i64;
        let (x, y) = camera.pixel([to_fixed(at[0]), height, to_fixed(at[1])]);
        let within = |value: f64, side: u32| value >= -margin && value <= f64::from(side) + margin;
        within(x, camera.width()) && within(y, camera.height())
    }

    /// Whether a thing `reach` world units about `at`, standing on
    /// `base`, is in the frame and [`LEAST_PIXELS`] across.
    pub fn shows(&self, at: WorldPoint, base: f64, reach: f64) -> bool {
        let Some(camera) = &self.camera else {
            return 2.0 * reach * self.round.scale(at) >= LEAST_PIXELS;
        };
        let margin = reach * self.px_per_unit;
        if 2.0 * margin < LEAST_PIXELS {
            return false;
        }
        let height = (base * HEIGHT_FIXED_PER_UNIT as f64).round() as i64;
        let (x, y) = camera.pixel([to_fixed(at[0]), height, to_fixed(at[1])]);
        let within = |value: f64, side: u32| value >= -margin && value <= f64::from(side) + margin;
        within(x, camera.width()) && within(y, camera.height())
    }
}

/// A box's reach from its model's origin, the farthest corner in space.
fn reach(model: &Model) -> f64 {
    let Some(bounds) = model.bounds() else {
        return 0.0;
    };
    let far = |axis: usize| {
        let [low, high] = bounds.map(|corner| corner[axis].abs());
        low.max(high) as f64 / FIXED_PER_UNIT as f64
    };
    (far(0) * far(0) + far(1) * far(1) + far(2) * far(2)).sqrt()
}

/// Trees go by quarters of a cell: the original has none in one whose middle is so near to a
/// track, east or west and north or south (`docs/evidence/woods-v1.md`).
const QUARTER: f64 = CELL_UNITS as f64 / 2.0;
const TRACK_CLEARED: f64 = 52.0;
/// How near to a building's wall no tree stands, in world units (declared).
const WALL_CLEARED: f64 = 8.0;

/// Where the trees of the map are gone for what stands there now.
pub struct Cleared {
    /// The quarters of cells that track has cleared.
    track: HashSet<[i64; 2]>,
    /// The buildings by the terrain cells they reach into.
    buildings: HashMap<[i64; 2], Vec<FootprintInput>>,
}

fn square(at: WorldPoint, side: f64) -> [i64; 2] {
    at.map(|value| (value / side).floor() as i64)
}

impl Cleared {
    pub fn of(input: &SceneInput) -> Cleared {
        let mut cleared = Cleared {
            track: HashSet::new(),
            buildings: HashMap::new(),
        };
        let middle = |a: [f64; 2], b: [f64; 2]| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
        let saved = input.saved_track.iter().map(|piece| {
            let [a, b, c, d] = piece.corners;
            vec![middle(a, b), middle(c, d)]
        });
        let lines = (input.player_track.iter()).map(|path| path.points.clone());
        for line in lines.chain(saved) {
            for leg in line.windows(2) {
                let [dx, dz] = [leg[1][0] - leg[0][0], leg[1][1] - leg[0][1]];
                let steps = (dx.hypot(dz) / (QUARTER / 4.0)).ceil().max(1.0);
                for step in 0..=steps as usize {
                    let part = step as f64 / steps;
                    let at = [leg[0][0] + dx * part, leg[0][1] + dz * part];
                    let ends = [-TRACK_CLEARED, TRACK_CLEARED]
                        .map(|by| at.map(|part| (part + by) / QUARTER - 0.5));
                    let [from, to] = [ends[0].map(f64::ceil), ends[1].map(f64::floor)];
                    for east in from[0] as i64..=to[0] as i64 {
                        let north = from[1] as i64..=to[1] as i64;
                        cleared.track.extend(north.map(|north| [east, north]));
                    }
                }
            }
        }
        let cell = CELL_UNITS as f64;
        for footprint in &input.footprints {
            let [x, z] = footprint.half_extent;
            let reach = x.hypot(z) + WALL_CLEARED;
            let [from, to] =
                [-reach, reach].map(|by| square(footprint.centre.map(|v| v + by), cell));
            for east in from[0]..=to[0] {
                for north in from[1]..=to[1] {
                    let here = cleared.buildings.entry([east, north]);
                    here.or_default().push(footprint.clone());
                }
            }
        }
        cleared
    }

    pub fn has(&self, at: WorldPoint) -> bool {
        let from = |other: WorldPoint| [at[0] - other[0], at[1] - other[1]];
        let on_track = self.track.contains(&square(at, QUARTER));
        let under = || {
            let here = self.buildings.get(&square(at, CELL_UNITS as f64));
            here.into_iter().flatten().any(|building| {
                let ([x, z], axis) = (from(building.centre), local_x_axis(building.heading));
                let along = [x * axis[0] + z * axis[1], z * axis[0] - x * axis[1]];
                (0..2).all(|side| along[side].abs() < building.half_extent[side] + WALL_CLEARED)
            })
        };
        on_track || under()
    }
}

/// The ground at a point, or 0 off the map.
pub(crate) fn ground(terrain: Option<&TerrainLayer>, at: WorldPoint) -> f64 {
    terrain
        .and_then(|terrain| raster3d::ground_at(terrain, at[0], at[1]))
        .unwrap_or(0.0)
}

/// No vehicle with its tender is longer than this, in world units.
const LONGEST: f64 = 80.0;

/// Leaves of a train's line what it can stand on. Its places on it stay as they are.
pub(crate) fn cut_to_the_train(train: &mut TrainInput) {
    let Some(head) = train.head_distance else {
        return;
    };
    let from = head - LONGEST * (train.vehicles + 1) as f64;
    let to = head + LONGEST;
    let (mut along, mut first, mut before) = (0.0, 0, 0.0);
    let mut last = train.centre_line.len();
    for (nth, leg) in train.centre_line.windows(2).enumerate() {
        if along <= from {
            (first, before) = (nth, along);
        }
        if along > to {
            last = nth + 1;
            break;
        }
        along += distance(leg[0], leg[1]);
    }
    train.centre_line.truncate(last);
    train.centre_line.drain(..first);
    train.head_distance = Some(head - before);
}

/// The raised track of some lines, each with the box about it, so that a place asks only
/// what is near.
struct RaisedBoxes<'a>(Vec<([WorldPoint; 2], &'a PlayerPathInput)>);

impl RaisedBoxes<'_> {
    fn of(tracks: &[PlayerPathInput]) -> RaisedBoxes<'_> {
        let boxed = |track| -> Option<([WorldPoint; 2], &PlayerPathInput)> {
            let track: &PlayerPathInput = track;
            let points = || track.raised.iter().flat_map(|raised| &raised.points);
            points().next()?;
            // One on the second of two tracks is a lane beside the line.
            let room = LANE + 1.01;
            let end = |pick: fn(f64, f64) -> f64, by: f64| {
                [0, 1].map(|axis| {
                    let all = points().map(|point| point.at[axis]);
                    all.reduce(pick).unwrap_or_default() + by
                })
            };
            Some(([end(f64::min, -room), end(f64::max, room)], track))
        };
        RaisedBoxes(tracks.iter().filter_map(boxed).collect())
    }

    /// [`raised_height`] over all of them.
    fn height(&self, at: WorldPoint) -> Option<f64> {
        let near = self.0.iter().filter(|([low, high], _)| {
            (0..2).all(|axis| (low[axis]..=high[axis]).contains(&at[axis]))
        });
        near.filter_map(|(_, track)| raised_height(std::slice::from_ref(track), at))
            .reduce(f64::max)
    }
}

/// The models of the trains the assets cover in full (claim C3): each
/// model with its origin behind its vehicle's front by the type's own front
/// coupler, the tender behind the engine, facing along the line and with
/// its wheels on the rail.
pub fn trains(
    trains: &[TrainInput],
    tracks: &[PlayerPathInput],
    covered: &[(usize, Vec<Rc<VehicleModel>>)],
    terrain: Option<&TerrainLayer>,
) -> Vec<ModelInput> {
    let mut models = Vec::new();
    let raised = RaisedBoxes::of(tracks);
    for train in trains {
        let Some(covered) = covered.iter().find(|(id, _)| *id == train.id) else {
            continue;
        };
        for (vehicle, model) in vehicles_of(train).into_iter().zip(&covered.1) {
            let Some((front, _)) = model.couplers else {
                continue;
            };
            let mut placed = vec![(Rc::clone(model), front)];
            if let Some((tender, behind)) = &model.tender {
                placed.push((Rc::clone(tender), front + behind));
            }
            for (model, from_front) in placed {
                let Some((at, along)) = vehicle.pose_at(&train.centre_line, from_front) else {
                    continue;
                };
                models.push(ModelInput {
                    beside: Beside::Train { id: train.id },
                    model: Rc::clone(&model.model),
                    at,
                    // The wheels' bottom on the rail, which the view
                    // draws this far over the ground.
                    base: raised.height(at).unwrap_or_else(|| ground(terrain, at))
                        + raster3d::TRACK_LIFT as f64
                        - model.lowest,
                    along,
                });
            }
        }
    }
    models
}

/// The original's models of a bridge. Each lies along its
/// `y` axis with its deck at height zero.
#[derive(Debug, Clone, Default)]
pub struct BridgeModels {
    /// Two pieces of a wooden bridge, about their middle.
    pub wood: Option<Rc<Model>>,
    /// The stone pier under either end of it, and of one of steel or of stone, about the middle of the end's
    /// piece, on the side of `-y`.
    pub abutment: Option<Rc<Model>>,
    /// Two pieces of a steel and of a stone bridge, about their middle. Nobody builds one;
    /// some maps start with them.
    pub steel: Option<Rc<Model>>,
    pub stone: Option<Rc<Model>>,
    /// Ten pieces of a suspension bridge about their tower.
    pub suspension: Option<Rc<Model>>,
    /// Its first end, and its last ones by their pieces: the tower at the
    /// origin, half a section on the side of `+y`, and the rest on the other.
    pub first_end: Option<Rc<Model>>,
    pub last_ends: Vec<(usize, Rc<Model>)>,
    /// A piece of a tunnel, about its middle: the first, whose mouth is on the side of `-y`,
    /// and any other. Of brick, and of concrete.
    pub tunnels: [Option<[Rc<Model>; 2]>; 2],
    /// The mast that carries the wire over electric track, on its left and on its right.
    pub masts: Option<[Rc<Model>; 2]>,
    /// The same for two tracks: no bridge of wood has them.
    pub two: Option<Rc<BridgeModels>>,
}

/// So many pieces from one mast to the next (`0x00493960`).
const MAST_EACH: usize = 6;
/// The wire over the track, and the one it hangs from, over the ground: where the masts' arms
/// end, and by the picture of both on the sheet.
const WIRES: [f64; 2] = [27.2, 32.4];
/// How the original tints track while one lays some (`0x0048b660`): that of others, whether
/// electric, whether double.
const TINTS: [[[raster3d::Rgb; 2]; 2]; 2] = [
    [
        [[0x00, 0x00, 0x5f], [0x20, 0x28, 0x88]],
        [[0x5f, 0x5f, 0xdf], [0x7f, 0x7f, 0xff]],
    ],
    [
        [[0xdf, 0x6f, 0x6f], [0xef, 0x7f, 0x7f]],
        [[0xff, 0xbf, 0xbf], [0xff, 0xcf, 0xcf]],
    ],
];
/// The grade as shown that is all red (`0x0048a7f0`).
const GRADE_RED: f64 = 6.0;

/// Which of the track that stands has a wire, by the middles of its pieces.
#[derive(Debug, Clone, Default)]
pub struct WiredAt(HashMap<[i64; 2], Vec<(WorldPoint, bool)>>);

impl WiredAt {
    fn square(at: WorldPoint) -> [i64; 2] {
        at.map(|part| (part / PIECES_APART).floor() as i64)
    }

    pub fn add(&mut self, from: WorldPoint, to: WorldPoint, electric: bool) {
        let middle = [0, 1].map(|axis| (from[axis] + to[axis]) / 2.0);
        let square = self.0.entry(Self::square(middle)).or_default();
        square.push((middle, electric));
    }

    /// Whether the piece nearest to a place has a wire.
    fn at(&self, place: WorldPoint) -> bool {
        let [x, z] = Self::square(place);
        let near = (-1..=1).flat_map(|east| (-1..=1).map(move |north| [x + east, z + north]));
        let near = near.filter_map(|square| self.0.get(&square)).flatten();
        let nearest = near
            .map(|(at, electric)| (distance(*at, place), *electric))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        nearest.is_some_and(|(far, electric)| electric && far <= PIECE)
    }
}

/// The tint of a part of the track while the Track tool is in hand: what is being drawn by
/// its grade, green when level, over yellow to red, and all else by what it is.
pub fn tint(part: &raster3d::Stretch, wired: &WiredAt) -> raster3d::Rgb {
    let [from, to] = part.ends;
    let (from_at, to_at) = ([from[0], from[2]], [to[0], to[2]]);
    if part.draft {
        let long = distance(from_at, to_at).max(1.0);
        let grade = engine::track::shown_grade((to[1] - from[1]).abs() / long);
        return crate::host::on_scale((1.0 - grade / GRADE_RED) as f32);
    }
    let electric = wired.at([0, 1].map(|axis| (from_at[axis] + to_at[axis]) / 2.0));
    TINTS[usize::from(part.others)][usize::from(electric)][usize::from(part.double)]
}

/// Where they are on the original's sheet of track, across it.
const WIRES_ON_SHEET: [f32; 2] = [78.0 / 512.0, 118.0 / 512.0];

/// What an electric line needs of itself for its masts and its wire.
pub struct Wired<'a> {
    pub points: &'a [WorldPoint],
    /// How high the ground or a bridge's deck is at each of them.
    pub heights: Vec<f64>,
    /// Of each leg between two points.
    pub legs: Vec<WiredLeg>,
}

/// The pieces of track in a map's file, by where they are: which way each goes, its number and
/// its mast.
#[derive(Debug, Clone, Default)]
pub struct SavedPieces(HashMap<[i64; 2], Vec<SavedPiece>>);

#[derive(Debug, Clone, Copy)]
struct SavedPiece {
    middle: WorldPoint,
    /// From the piece before it to the one after.
    way: WorldPoint,
    number: u32,
    electric: bool,
    /// Its mast, if one stands on it: whether that is the one for a first piece.
    mast: Option<bool>,
    /// Whether there is a wire over the piece before it and over the one after.
    linked: [bool; 2],
}

/// The side of a square of pieces, and how far a line's piece is from the file's at the most.
const PIECES_APART: f64 = 40.0;
const SAME_PIECE: f64 = 12.0;

impl SavedPieces {
    pub fn new(pieces: &[rt3_kit::standing::Piece], masts: &BTreeMap<u32, bool>) -> SavedPieces {
        let numbers: HashMap<u32, bool> = (pieces.iter())
            .map(|piece| (piece.slot, piece.state.electric))
            .collect();
        let mut all = SavedPieces::default();
        for piece in pieces {
            let [a, b] = piece.ends;
            let one = SavedPiece {
                middle: [0, 1].map(|axis| (a[axis] + b[axis]) / 2.0),
                way: [0, 1].map(|axis| b[axis] - a[axis]),
                number: piece.slot,
                electric: piece.state.electric,
                mast: masts.get(&piece.slot).copied(),
                linked: piece.state.neighbors.map(|other| {
                    other.is_some_and(|other| numbers.get(&other).copied().unwrap_or(false))
                }),
            };
            all.0
                .entry(square(one.middle, PIECES_APART))
                .or_default()
                .push(one);
        }
        all
    }

    fn at(&self, middle: WorldPoint) -> Option<&SavedPiece> {
        let [x, z] = square(middle, PIECES_APART);
        let squares = (x - 1..=x + 1).flat_map(|x| (z - 1..=z + 1).map(move |z| [x, z]));
        let near = squares.filter_map(|square| self.0.get(&square)).flatten();
        let away = |one: &&SavedPiece| distance(one.middle, middle);
        let found = near.min_by(|a, b| away(a).total_cmp(&away(b)));
        found.filter(|one| away(one) < SAME_PIECE)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WiredLeg {
    pub electric: bool,
    pub on: Under,
    pub double: bool,
    /// False for the second half of a piece.
    pub begins: bool,
}

/// What is under a leg.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Under {
    Ground,
    /// A bridge or its ramp.
    Bridge,
    Tunnel,
}

/// A path that is only being drawn, as pieces with a wire, and how high its bridges are.
pub fn drafted(
    path: &PlayerPathInput,
    terrain: Option<&TerrainLayer>,
) -> (Vec<WorldPoint>, Vec<f64>, Vec<WiredLeg>) {
    let mut points: Vec<WorldPoint> = path.points.first().copied().into_iter().collect();
    // From piece to piece along it, and what is left at its end.
    let mut left = PIECE;
    for pair in path.points.windows(2) {
        let far = distance(pair[0], pair[1]);
        let mut at = left;
        while at < far {
            let share = at / far;
            points.push([0, 1].map(|axis| pair[0][axis] + (pair[1][axis] - pair[0][axis]) * share));
            at += PIECE;
        }
        left = at - far;
    }
    let last = path.points.last().copied();
    if let Some(end) = last.filter(|end| points.last().is_some_and(|at| distance(*at, *end) > 1.0))
    {
        points.push(end);
    }
    let leg = |nth: usize| {
        let middle = (nth as f64 + 0.5) * PIECE;
        let raised = path.raised.iter();
        let mut raised = raised.filter(|one| (one.from()..=one.to()).contains(&middle));
        WiredLeg {
            electric: true,
            on: match raised.next().map(|one| one.bridge) {
                None => Under::Ground,
                Some(Some(bridge::BridgeKind::Tunnel)) => Under::Tunnel,
                Some(_) => Under::Bridge,
            },
            double: path
                .double
                .iter()
                .any(|[from, to]| (*from..=*to).contains(&middle)),
            begins: true,
        }
    };
    let legs = (0..points.len().saturating_sub(1)).map(leg).collect();
    let height = |(nth, at): (usize, &WorldPoint)| {
        let along = nth as f64 * PIECE;
        let raised = path.raised.iter().flat_map(|one| one.points.windows(2));
        let mut on = raised.filter(|pair| (pair[0].along..=pair[1].along).contains(&along));
        on.next().map_or_else(
            || ground(terrain, *at),
            |pair| {
                let share = (along - pair[0].along) / (pair[1].along - pair[0].along).max(1e-6);
                pair[0].height + (pair[1].height - pair[0].height) * share
            },
        )
    };
    let heights = points.iter().enumerate().map(height).collect();
    (points, heights, legs)
}

/// The masts along a line as the original has them: on the first piece with a wire and the
/// last, at their outer ends, and on every sixth between, by the piece's number; and none on
/// a bridge or in a tunnel. All stand on the right of the way from each piece to the next. On
/// track that had its wire on the map they stand as the map's file has them. A
/// player's pieces follow each other back from where the line was drawn to, and are counted
/// from there, for they have no numbers here.
pub fn masts(
    line: &Wired,
    saved: &SavedPieces,
    models: &BridgeModels,
    sight: Option<&Sight>,
) -> Vec<ModelInput> {
    // The legs of each piece.
    let mut pieces: Vec<std::ops::Range<usize>> = Vec::new();
    for (leg, one) in line.legs.iter().enumerate() {
        match pieces.last_mut().filter(|_| !one.begins) {
            Some(piece) => piece.end = leg + 1,
            None => pieces.push(leg..leg + 1),
        }
    }
    let electric = |piece: Option<usize>| {
        let piece = piece.and_then(|piece| pieces.get(piece));
        piece.is_some_and(|piece| line.legs[piece.start].electric)
    };
    let mast = |(nth, piece): (usize, &std::ops::Range<usize>)| {
        let own = line.legs[piece.start];
        if !own.electric || own.on != Under::Ground {
            return None;
        }
        let (from, to) = (*line.points.get(piece.start)?, *line.points.get(piece.end)?);
        let far = distance(from, to);
        if far < 1e-6 {
            return None;
        }
        let along = [0, 1].map(|axis| (to[axis] - from[axis]) / far);
        let at = [0, 1].map(|axis| (from[axis] + to[axis]) / 2.0);
        let saved = saved.at(at);
        let with_the_line =
            saved.is_some_and(|one| one.way[0] * along[0] + one.way[1] * along[1] > 0.0);
        let number = saved.map_or(pieces.len() - 1 - nth, |one| one.number as usize);
        let mut beside = [electric(nth.checked_sub(1)), electric(Some(nth + 1))];
        if !with_the_line {
            beside.reverse();
        }
        let linked = saved.map_or([false; 2], |one| one.linked);
        let [first, last] = [0, 1].map(|side| !beside[side] && !linked[side]);
        let first = match saved.filter(|one| one.electric) {
            Some(one) => one.mast?,
            None if first || last || number.is_multiple_of(MAST_EACH) => first,
            None => return None,
        };
        let set = match (&models.two, own.double) {
            (Some(two), true) => two.masts.as_ref()?,
            _ => models.masts.as_ref()?,
        };
        let model = &set[usize::from(first)];
        let base = (line.heights.get(piece.start)? + line.heights.get(piece.end)?) / 2.0;
        let shows = sight.is_none_or(|sight| sight.shows(at, base, reach(model)));
        shows.then(|| ModelInput {
            beside: Beside::Bridge {
                path: usize::MAX,
                span: 0,
            },
            model: Rc::clone(model),
            at,
            base,
            // They look back along the way of the pieces.
            along: along.map(|part| if with_the_line { -part } else { part }),
        })
    };
    pieces.iter().enumerate().filter_map(mast).collect()
}

/// The wire over a line: a ribbon that stands over each of its tracks, with the wire at its
/// foot and the one it hangs from at its top.
pub fn wires(line: &Wired, sight: Option<&Sight>) -> Vec<raster3d::Strip> {
    let legs = line.points.windows(2).zip(&line.legs).enumerate();
    let mut far = 0.0;
    let mut strips = Vec::new();
    for (nth, (pair, leg)) in legs {
        let long = distance(pair[0], pair[1]);
        let begin = far;
        far += long;
        let Some(heights) = line.heights.get(nth..nth + 2) else {
            break;
        };
        let shows = sight.is_none_or(|sight| sight.shows(pair[0], heights[0], long + 40.0));
        if !leg.electric || leg.on == Under::Tunnel || long < 1e-6 || !shows {
            continue;
        }
        let along = [0, 1].map(|axis| (pair[1][axis] - pair[0][axis]) / long);
        let sides: &[f64] = match leg.double {
            true => &[-client_core::scene::LANE, client_core::scene::LANE],
            false => &[0.0],
        };
        for side in sides {
            let corner = |end: usize, wire: usize| {
                let [x, z] = [
                    pair[end][0] + along[1] * side,
                    pair[end][1] - along[0] * side,
                ];
                let place = [x, heights[end] + WIRES[wire], z];
                let on = [
                    WIRES_ON_SHEET[wire],
                    ((begin + long * end as f64) / PIECE) as f32,
                ];
                let fixed = place.map(|value| (value * FIXED_PER_UNIT as f64).round() as i64);
                (fixed, on)
            };
            let [a, b, c, d] = [corner(0, 0), corner(1, 0), corner(1, 1), corner(0, 1)];
            strips.extend([[a, b, c], [a, c, d]].map(|corners| raster3d::Strip {
                corners: corners.map(|(place, _)| place),
                layer: raster3d::Layer::Wire,
                on: corners.map(|(_, on)| on),
                tint: None,
            }));
        }
    }
    strips
}

/// From this year on tunnels are of concrete. Declared: the original has both, and which it
/// takes when was not found.
const CONCRETE_FROM: i32 = 1920;

/// The pieces of a tunnel: a mouth at either end and what is between them, which the hill
/// hides where it is high enough.
fn tunnel(
    raised: &Raised,
    [mouth, inner]: &[Rc<Model>; 2],
    beside: Beside,
    sight: Option<&Sight>,
) -> Vec<ModelInput> {
    let long = raised.to() - raised.from();
    let pieces = (long / PIECE).round().max(1.0);
    let at = |along: f64| {
        let mut pairs = raised.points.windows(2);
        let last = raised.points.len().checked_sub(2)?;
        let nth = pairs
            .position(|pair| along <= pair[1].along)
            .unwrap_or(last);
        let (a, b) = (raised.points.get(nth)?, raised.points.get(nth + 1)?);
        let part = ((along - a.along) / (b.along - a.along)).clamp(0.0, 1.0);
        let place = [0, 1].map(|axis| a.at[axis] + (b.at[axis] - a.at[axis]) * part);
        Some((place, a.height + (b.height - a.height) * part))
    };
    let piece = |nth: usize| {
        let ends = [nth, nth + 1].map(|end| raised.from() + long * end as f64 / pieces);
        let (from, _) = at(ends[0])?;
        let (to, _) = at(ends[1])?;
        let (middle, base) = at((ends[0] + ends[1]) / 2.0)?;
        let far = distance(from, to);
        if far < 1.0 {
            return None;
        }
        let way = [0, 1].map(|axis| (to[axis] - from[axis]) / far);
        let last = nth + 1 == pieces as usize;
        let model = if nth == 0 || last { mouth } else { inner };
        let shows = sight.is_none_or(|sight| sight.shows(middle, base, reach(model)));
        shows.then(|| ModelInput {
            beside,
            model: Rc::clone(model),
            at: middle,
            base,
            along: if last && nth > 0 {
                way.map(|part| -part)
            } else {
                way
            },
        })
    };
    (0..pieces as usize).filter_map(piece).collect()
}

/// How far a bridge's line may leave a straight model of it, in world units: a
/// span that bends more is left to the view's own shape.
const MOST_BEND: f64 = 4.0;

/// Half a section of a suspension bridge, and half a piece of track.
const HALF_SECTION: f64 = 5.0 * PIECE;
const HALF_PIECE: f64 = PIECE / 2.0;

/// The models of the bridges of the tracks: a model for each span, and a pier
/// at either end of a wooden bridge.
pub fn bridges(
    tracks: &[PlayerPathInput],
    models: &BridgeModels,
    year: i32,
    sight: Option<&Sight>,
) -> Vec<ModelInput> {
    let mut placed = Vec::new();
    for track in tracks {
        let mut counted = 0;
        for raised in &track.raised {
            let Some(kind) = raised.bridge else {
                continue;
            };
            let start = raised.from();
            let middle = (start + raised.to()) / 2.0;
            let mut double = track.double.iter();
            let double = double.any(|[from, to]| (*from..=*to).contains(&middle));
            let models = match (double, &models.two) {
                (false, _) => models,
                (true, Some(two)) => two,
                // The view's own shape is wide enough.
                (true, None) => {
                    counted += spans(kind, raised.to() - start).len();
                    continue;
                }
            };
            if kind == BridgeKind::Tunnel {
                let beside = Beside::Bridge {
                    path: track.path,
                    span: counted,
                };
                if let Some(models) = &models.tunnels[usize::from(year >= CONCRETE_FROM)] {
                    placed.extend(tunnel(raised, models, beside, sight));
                }
                counted += spans(kind, raised.to() - start).len();
                continue;
            }
            let at = |along: f64| {
                raised.points.windows(2).find_map(|pair| {
                    let (a, b) = (pair[0], pair[1]);
                    let part = (start + along - a.along) / (b.along - a.along);
                    (part <= 1.0 || b.along >= raised.to()).then(|| {
                        let part = part.clamp(0.0, 1.0);
                        [0, 1].map(|axis| a.at[axis] + (b.at[axis] - a.at[axis]) * part)
                    })
                })
            };
            let all = spans(kind, raised.to() - start);
            for (index, span) in all.iter().enumerate() {
                let beside = Beside::Bridge {
                    path: track.path,
                    span: counted + index,
                };
                let (Some(from), Some(to)) = (at(span.from), at(span.to)) else {
                    continue;
                };
                let bends = raised.points.iter().any(|point| {
                    (span.from..=span.to).contains(&(point.along - start))
                        && from_segment(point.at, from, to) > MOST_BEND
                });
                let far = distance(from, to);
                let Some((model, length, tower)) = model_of(models, kind, span) else {
                    continue;
                };
                // A deck cut short by another is none of the models' lengths.
                if bends || far < 0.8 * length {
                    continue;
                }
                let along = [(to[0] - from[0]) / far, (to[1] - from[1]) / far];
                let back = along.map(|part| -part);
                let base = raised.points[0].height;
                let mut stand = |model: &Rc<Model>, from: WorldPoint, on: f64, way: WorldPoint| {
                    let at = [from[0] + way[0] * on, from[1] + way[1] * on];
                    if sight.is_none_or(|sight| sight.shows(at, base, reach(model))) {
                        placed.push(ModelInput {
                            beside,
                            model: Rc::clone(model),
                            at,
                            base,
                            along: way,
                        });
                    }
                };
                match span.part {
                    // The last end is turned about: its free side is `-y`.
                    SpanPart::End { last: true, .. } => stand(model, to, tower, back),
                    SpanPart::End { .. } => stand(model, from, tower, along),
                    SpanPart::Section => stand(model, from, far / 2.0, along),
                }
                // A pier of stone ends these, as in what the original saves.
                let ends = [BridgeKind::Wood, BridgeKind::Steel, BridgeKind::Stone];
                let pier = models.abutment.as_ref().filter(|_| ends.contains(&kind));
                if let Some(pier) = pier {
                    if index == 0 {
                        stand(pier, from, HALF_PIECE, along);
                    }
                    if index + 1 == all.len() {
                        stand(pier, to, HALF_PIECE, back);
                    }
                }
            }
            counted += all.len();
        }
    }
    placed
}

/// The model of a span, its length, and for an end of a suspension bridge how
/// far its tower stands from the end.
fn model_of<'a>(
    models: &'a BridgeModels,
    kind: BridgeKind,
    span: &Span,
) -> Option<(&'a Rc<Model>, f64, f64)> {
    match (kind, span.part) {
        (BridgeKind::Wood, _) => Some((models.wood.as_ref()?, 2.0 * PIECE, 0.0)),
        (BridgeKind::Steel, _) => Some((models.steel.as_ref()?, 2.0 * PIECE, 0.0)),
        (BridgeKind::Stone, _) => Some((models.stone.as_ref()?, 2.0 * PIECE, 0.0)),
        // The view's own shapes.
        (BridgeKind::Overpass | BridgeKind::Tunnel, _) => None,
        (BridgeKind::Suspension, SpanPart::Section) => {
            Some((models.suspension.as_ref()?, 2.0 * HALF_SECTION, 0.0))
        }
        (BridgeKind::Suspension, SpanPart::End { pieces, last }) => {
            let model = match last {
                false => models.first_end.as_ref(),
                true => models
                    .last_ends
                    .iter()
                    .find(|(own, _)| *own == pieces)
                    .map(|(_, model)| model),
            };
            let length = pieces as f64 * PIECE;
            Some((model?, length, length - HALF_SECTION))
        }
    }
}

/// The models of the footprints whose saved type, by slot in `types`, has
/// one: each at its footprint's centre, turned as the footprint is and
/// standing on the ground at its middle, as in the original. With a `sight`, a building that
/// would not show keeps its declared box; a station is always placed.
pub fn buildings(
    footprints: &[FootprintInput],
    types: &HashMap<usize, &str>,
    models: &BuildingModels,
    terrain: Option<&TerrainLayer>,
    sight: Option<&Sight>,
) -> Vec<ModelInput> {
    footprints
        .iter()
        .filter_map(|footprint| {
            let building_type = types.get(&footprint.slot)?;
            let model = models.of(footprint.kind, building_type)?;
            // The footprint's local Z, a quarter turn from its local X.
            let x_axis = local_x_axis(footprint.heading);
            let along = [-x_axis[1], x_axis[0]];
            let depth = sunk(building_type).unwrap_or(0.0);
            let base = ground(terrain, footprint.centre) - depth;
            let shows = footprint.kind == BuildingKind::Station
                || sight.is_none_or(|sight| sight.shows(footprint.centre, base, reach(model)));
            shows.then(|| ModelInput {
                beside: Beside::Footprint {
                    slot: footprint.slot,
                },
                model: Rc::clone(model),
                at: footprint.centre,
                base,
                along,
            })
        })
        .collect()
}

/// By how much worn earth goes beyond a building, in world units: measured in a game that
/// the original saved, to the ten units or so that its picture can tell.
pub(crate) const WORN: f64 = 10.0;
/// The seconds from one spark of an engine to the next, while it drives: 0.4 to 0.5 in the
/// original.
const SPARK_EACH: f64 = 0.45;

/// Where the original's end of track has the top of its bank, under its own origin, and how
/// far behind its origin the track is over, by its model.
const STOP_BANK: f64 = 10.7;
const STOP_BACK: f64 = 11.9;

/// The original's end of a track that meets nothing.
pub fn stop(stop: &raster3d::Stop, art: &TrackArt) -> Option<gpu3d::Thing> {
    let model = art.stops[usize::from(stop.double)].as_ref()?;
    let [x, height, z] = stop.at;
    Some(gpu3d::Thing {
        model: Rc::clone(model),
        at: [
            x - stop.along[0] * STOP_BACK,
            height + STOP_BANK,
            z - stop.along[1] * STOP_BACK,
        ],
        along: stop.along.map(|part| -part),
        sieve: false,
        tint: None,
    })
}

/// The ways of a model that stands somewhere: from its own place, across and along, to one
/// on the map.
fn placed(one: &ModelInput) -> Option<impl Fn(f64, f64) -> WorldPoint> {
    let long = one.along[0].hypot(one.along[1]);
    let ([x, z], along) = (one.at, one.along.map(|part| part / long));
    (long.is_finite() && long > 0.0).then_some(move |across: f64, on: f64| {
        [
            x + across * along[1] + on * along[0],
            z - across * along[0] + on * along[1],
        ]
    })
}

/// The worn earth under models of buildings.
pub fn worn(standing: &[ModelInput]) -> Vec<gpu3d::Worn> {
    let one = |one: &ModelInput| {
        let [[x0, y0, _], [x1, y1, _]] = (one.model.bounds()?)
            .map(|corner| corner.map(|steps| steps as f64 / FIXED_PER_UNIT as f64));
        Some(gpu3d::Worn {
            at: placed(one)?((x0 + x1) / 2.0, (y0 + y1) / 2.0),
            along: one.along,
            half: [x1 - x0, y1 - y0].map(|side| side / 2.0 + WORN),
        })
    };
    standing.iter().filter_map(one).collect()
}

/// What is about buildings that stand.
#[derive(Debug, Default)]
pub struct About {
    /// What was built on, and the parts that stand still.
    pub things: Vec<gpu3d::Thing>,
    pub parts: Vec<Working>,
    pub smoke: Vec<gpu3d::Smoke>,
    pub lamps: Vec<gpu3d::Lamp>,
}

impl About {
    /// Gives each the colour that it has where it stands, in an overview.
    pub fn tint(&mut self, colour: &dyn Fn(WorldPoint) -> Option<raster3d::Rgb>) {
        let parts = self.parts.iter_mut().map(|one| &mut one.thing);
        for thing in self.things.iter_mut().chain(parts) {
            thing.tint = colour([thing.at[0], thing.at[2]]);
        }
    }

    /// About models of buildings, of which some are upgraded, by the slot of their footprint.
    pub fn of(
        standing: &[ModelInput],
        models: &BuildingModels,
        upgraded: &dyn Fn(usize) -> bool,
    ) -> About {
        let mut about = About::default();
        for one in standing {
            let Some(fittings) = models.fittings(&one.model) else {
                continue;
            };
            about.add(one, fittings);
            let Beside::Footprint { slot } = one.beside else {
                continue;
            };
            if let Some((model, later)) = fittings.later.as_ref().filter(|_| upgraded(slot)) {
                let one = ModelInput {
                    model: Rc::clone(model),
                    ..one.clone()
                };
                about.things.push(gpu3d::Thing::of(&one, false));
                about.add(&one, later);
            }
        }
        about
    }

    fn add(&mut self, one: &ModelInput, fittings: &Fittings) {
        self.smoke.extend(smoke_over(one, &fittings.chimneys));
        self.lamps.extend(lamps_on(one, &fittings.lamps));
        for fitting in &fittings.parts {
            let thing = gpu3d::Thing {
                model: Rc::clone(&fitting.model),
                ..gpu3d::Thing::of(one, false)
            };
            if fitting.swings.is_none() && !fitting.works.moves(fitting.part) {
                self.things.push(thing);
                continue;
            }
            self.parts.push(Working {
                thing,
                part: fitting.part,
                hub: fitting.hub,
                works: Rc::clone(&fitting.works),
                swings: fitting.swings,
                ahead: (one.at[0] * 7.0 + one.at[1] * 13.0).rem_euclid(20_000.0),
            });
        }
    }
}

/// A farm's field: the first of its 8 by 8 cells, column and row, and which of them are sown.
/// The highest bit of a row is its first column.
#[derive(Debug, Clone, PartialEq)]
pub struct Sown {
    pub first: [usize; 2],
    pub rows: [u8; 8],
    /// Its plant, as the installation names it.
    pub crop: String,
}

impl Sown {
    /// The cells that are sown, column and row.
    pub fn cells(&self) -> impl Iterator<Item = [usize; 2]> + '_ {
        let [col, row] = self.first;
        let sown = |[dx, dz]: &[usize; 2]| self.rows[*dz] >> (7 - dx) & 1 == 1;
        let all = (0..8).flat_map(|dz| (0..8).map(move |dx| [dx, dz]));
        all.filter(sown).map(move |[dx, dz]| [col + dx, row + dz])
    }
}

/// The lamps that a model has, where it stands. A light of the second kind has a cone: two
/// angles in degrees, taken for its bright and its whole width, and where it goes to.
pub fn lamps_on(one: &ModelInput, lights: &[Light]) -> Vec<gpu3d::Lamp> {
    let Some(place) = placed(one) else {
        return Vec::new();
    };
    let at = |own: [f32; 3]| {
        let [across, on, up] = own.map(f64::from);
        let [x, z] = place(across, on);
        [x, one.base + up, z]
    };
    let lamp = |light: &Light| {
        let [inner, outer, strength, red, green, blue] = light.values.map(f64::from);
        let from = at(light.position);
        let cone = light.trailing.map(|to| {
            let to = at(to);
            let by: [f64; 3] = std::array::from_fn(|axis| to[axis] - from[axis]);
            let long = by.iter().map(|part| part * part).sum::<f64>().sqrt();
            let half = ((inner + outer) / 4.0).clamp(1.0, 60.0).to_radians();
            (by, 2.0 * long * half.tan())
        });
        gpu3d::Lamp {
            at: from,
            colour: [red, green, blue].map(|part| part.clamp(0.0, 1.0)),
            strength: strength.clamp(0.0, 1.0),
            cone,
        }
    };
    lights.iter().map(lamp).collect()
}

/// What a kind of smoke lets out at a place `[x, height, z]`, where `way` turns the model's
/// ways, across and along, to the map's. A `large` one is larger, and there for longer.
fn let_out(
    kind: &Emitter,
    at: [f64; 3],
    way: &dyn Fn(f64, f64) -> WorldPoint,
    large: f64,
    own: f64,
) -> gpu3d::Smoke {
    let [first, last] = kind.colours;
    let picture = match kind.particle.to_ascii_lowercase().as_str() {
        "steam" => gpu3d::Puff::Steam,
        // It flashes by how fast it is gone.
        "sparkle" => gpu3d::Puff::Spark(1.0 / f64::from(kind.spread[0]).max(0.1)),
        "waterdrop" => gpu3d::Puff::Water,
        "coal" => gpu3d::Puff::Coal,
        "iron" => gpu3d::Puff::Iron,
        "bauxite" => gpu3d::Puff::Bauxite,
        "money" => gpu3d::Puff::Money,
        _ => gpu3d::Puff::Smoke,
    };
    // It goes across, along and up there; and here the height is second.
    let turned = |[across, on, up]: [f32; 3]| {
        let (across, on) = (f64::from(across), f64::from(on));
        let [x, z] = if kind.turns {
            way(across, on)
        } else {
            [across, on]
        };
        [x, f64::from(up), z]
    };
    let life = (f64::from(kind.life) * large).max(0.2);
    let puffs = life / (f64::from(kind.each) * large).max(0.02);
    let (later, turns) = kind.later.map_or(([0.0; 3], 1.0), |(later, turns)| {
        (turned(later), f64::from(turns).clamp(0.0, 1.0))
    });
    let [across, on, up] = kind.spread.map(|part| f64::from(part).abs());
    let smoke = gpu3d::Smoke {
        at,
        speed: turned(kind.speed),
        spread: [across, up, on],
        later,
        turns,
        about: f64::from(kind.about),
        pull: if kind.falls { f64::from(PULL) } else { 0.0 },
        gathers: kind.gathers,
        sizes: kind.sizes.map(|size| f64::from(size) * large),
        colours: match kind.changes {
            true => [first, last],
            false => [first, first],
        },
        dense: f64::from(kind.dense),
        fades: match kind.fades {
            Fades::AtTheEnd => gpu3d::Fades::AtTheEnd(0.1),
            Fades::Late => gpu3d::Fades::AtTheEnd(0.3),
            Fades::Never => gpu3d::Fades::Never,
            Fades::BothWays => gpu3d::Fades::BothWays,
        },
        picture,
        life,
        puffs: (puffs as u32).clamp(1, gpu3d::PUFFS),
        drift: [0.0; 2],
        own: own.fract().abs(),
    };
    match picture {
        gpu3d::Puff::Spark(_) => gpu3d::Smoke {
            life: SPARK_EACH,
            puffs: 1,
            ..smoke
        },
        _ => smoke,
    }
}

/// What a kind lets out at a place of the map, whose ways are the map's.
pub fn let_out_at(kind: &Emitter, at: [f64; 3], large: f64) -> gpu3d::Smoke {
    let_out(kind, at, &|across, on| [across, on], large, 0.0)
}

/// The smoke over the chimneys that a model has, and what falls or spouts there.
pub fn smoke_over(one: &ModelInput, chimneys: &[Chimney]) -> Vec<gpu3d::Smoke> {
    let Some(place) = placed(one) else {
        return Vec::new();
    };
    let zero = place(0.0, 0.0);
    let way = |across: f64, on: f64| {
        let [x, z] = place(across, on);
        [x - zero[0], z - zero[1]]
    };
    let over = |(nth, chimney): (usize, &Chimney)| {
        let [across, on, up] = chimney.place.map(f64::from);
        let [x, z] = place(across, on);
        // A building keeps its place, and a train its number.
        let own = match one.beside {
            Beside::Train { id } => id as f64 * 0.618,
            _ => x * 0.137 + z * 0.311,
        };
        let at = [x, one.base + up, z];
        let_out(&chimney.kind, at, &way, 1.0, own + nth as f64 * 0.37)
    };
    chimneys.iter().enumerate().map(over).collect()
}

/// The places along a locomotive where it burns after a crash, in shares of its length from its
/// middle, and how high: by eye beside the original.
const BURNS: [f64; 3] = [-0.37, 0.0, 0.37];
const BURNS_UP: f64 = 8.0;
/// How large that is, for each unit of half its length: by eye, for the program goes by the size
/// of the model (`0x005cb660`).
const LARGE: f64 = 0.029;

/// What a locomotive lets out that broke down or crashed (`0x0045cf40`, `0x0045cc90`).
pub fn mishap_on(one: &ModelInput, kinds: &[Emitter], crash: bool) -> Vec<gpu3d::Smoke> {
    let Some((place, bounds)) = placed(one).zip(one.model.bounds()) else {
        return Vec::new();
    };
    let [low, high] = bounds.map(|corner| corner[1] as f64 / FIXED_PER_UNIT as f64);
    let (middle, long) = ((low + high) / 2.0, high - low);
    let (names, places) = match crash {
        true => (
            &["BrokenDown_Steam", "Crash_SmokeA", "FlamespoutB"][..],
            &BURNS[..],
        ),
        false => (&["BrokenDown_Smoke", "BrokenDown_Steam"][..], &BURNS[1..2]),
    };
    let kinds = |name: &&str| kinds.iter().find(|one| one.name == **name);
    let kinds: Vec<&Emitter> = names.iter().filter_map(kinds).collect();
    let mut all = Vec::new();
    for (nth, share) in places.iter().enumerate() {
        let [x, z] = place(0.0, middle + share * long);
        let at = [x, one.base + BURNS_UP, z];
        for (kind, one) in kinds.iter().zip(0..) {
            let own = nth as f64 * 0.37 + f64::from(one) * 0.21;
            let plain = |across: f64, on: f64| [across, on];
            all.push(let_out(kind, at, &plain, long / 2.0 * LARGE, own));
        }
    }
    all
}

/// The corners on the ground of the box from `low` to `high` along the
/// axes given, about `at`.
fn corners(
    at: WorldPoint,
    x_axis: WorldPoint,
    along: WorldPoint,
    low: [f64; 2],
    high: [f64; 2],
) -> [WorldPoint; 4] {
    [
        [low[0], low[1]],
        [high[0], low[1]],
        [high[0], high[1]],
        [low[0], high[1]],
    ]
    .map(|[x, y]| {
        [
            at[0] + x_axis[0] * x + along[0] * y,
            at[1] + x_axis[1] * x + along[1] * y,
        ]
    })
}

/// Whether a saved type is a dwelling: a style's name, `House` and a
/// number, as the shipped types are named (`TudorHouse03`). `SchoolHouse`
/// and `Warehouse` are not.
fn is_dwelling(building_type: &str) -> bool {
    building_type
        .rsplit_once("House")
        .is_some_and(|(style, number)| {
            !style.is_empty()
                && !number.is_empty()
                && number.bytes().all(|byte| byte.is_ascii_digit())
        })
}

/// Half a marker house's box, across and along, in world units: about the
/// size of the shipped dwellings.
const HOUSE_HALF: [[f64; 2]; 3] = [[26.0, 18.0], [21.0, 17.0], [17.0, 15.0]];
/// How high each house's eaves and ridge stand.
const HOUSE_HEIGHTS: [[f64; 2]; 3] = [[22.0, 42.0], [30.0, 48.0], [16.0, 32.0]];
/// The walls and the roof of each house.
const HOUSE_COLOURS: [[[u8; 3]; 2]; 3] = [
    [[236, 226, 200], [176, 62, 44]],
    [[226, 206, 168], [150, 52, 40]],
    [[244, 240, 230], [198, 88, 58]],
];
const WINDOW: [u8; 3] = [70, 78, 96];
/// How far a house's walls go down below the ground at its middle, so none
/// hangs over a slope.
const HOUSE_FOOTING: f64 = 30.0;

/// The street plan every town marker takes, before it is turned: where
/// each house stands, whether its front runs along the main street (local
/// X) or across it, and which house it is. The nearest to the middle come
/// first; the middle itself stays open.
const PLAN: [([f64; 2], bool, usize); 18] = [
    ([-46.0, 44.0], true, 1),
    ([46.0, -44.0], true, 1),
    ([48.0, 44.0], true, 0),
    ([-48.0, -44.0], true, 0),
    ([-112.0, 42.0], true, 0),
    ([112.0, -42.0], true, 2),
    ([112.0, 42.0], true, 1),
    ([-110.0, -42.0], true, 2),
    ([-34.0, 108.0], false, 0),
    ([36.0, 110.0], false, 2),
    ([-36.0, -108.0], false, 1),
    ([34.0, -110.0], false, 0),
    ([-174.0, 40.0], true, 2),
    ([176.0, -42.0], true, 0),
    ([180.0, 44.0], true, 2),
    ([-36.0, 168.0], false, 2),
    ([38.0, -172.0], false, 1),
    ([-180.0, -44.0], true, 1),
];

/// The authored houses of a town marker (declared): three plain gabled
/// models with textures of their own, drawn with or without an
/// installation.
#[derive(Debug, Clone)]
pub struct TownHouses {
    houses: [Rc<Model>; 3],
}

impl Default for TownHouses {
    fn default() -> TownHouses {
        TownHouses::new()
    }
}

impl TownHouses {
    pub fn new() -> TownHouses {
        TownHouses {
            houses: std::array::from_fn(|house| Rc::new(authored(house))),
        }
    }

    /// The houses of every town of `places` that `footprints` has no
    /// dwelling for: up to eighteen about the town's marker, on dry ground,
    /// clear of the footprints and of the `track` already laid, and shown
    /// in `sight`. A place of the plan that is not free is left empty: the
    /// others do not move when the player builds.
    pub fn stand(
        &self,
        places: &[Place],
        footprints: &[FootprintInput],
        types: &HashMap<usize, &str>,
        track: &[Vec<WorldPoint>],
        terrain: &TerrainLayer,
        sight: &Sight,
    ) -> Vec<ModelInput> {
        let mut models = Vec::new();
        for (town, place) in places.iter().enumerate() {
            let base = ground(Some(terrain), place.at);
            if !sight.shows(place.at, base, TOWN_REACH) {
                continue;
            }
            let near = |at: WorldPoint, reach: f64| distance(at, place.at) <= reach;
            if footprints.iter().any(|footprint| {
                near(footprint.centre, TOWN_REACH)
                    && types
                        .get(&footprint.slot)
                        .is_some_and(|building_type| is_dwelling(building_type))
            }) {
                continue;
            }
            let near_track: Vec<[WorldPoint; 2]> = track
                .iter()
                .flat_map(|line| line.windows(2))
                .map(|pair| [pair[0], pair[1]])
                .filter(|[a, b]| from_segment(place.at, *a, *b) <= TOWN_REACH)
                .collect();
            // Each town's streets run their own way.
            let main = local_x_axis(town as f64 * 0.7);
            let cross = [-main[1], main[0]];
            for ([x, y], along_main, house) in PLAN {
                let at = [
                    place.at[0] + main[0] * x + cross[0] * y,
                    place.at[1] + main[1] * x + cross[1] * y,
                ];
                let x_axis = if along_main { main } else { cross };
                let along = [-x_axis[1], x_axis[0]];
                let [half_x, half_y] = HOUSE_HALF[house];
                let model = &self.houses[house];
                let box_ = corners(at, x_axis, along, [-half_x, -half_y], [half_x, half_y]);
                let half = length([half_x, half_y]);
                let free = box_.iter().chain([&at]).all(|point| dry(terrain, *point))
                    && !footprints
                        .iter()
                        .any(|footprint| within(footprint, at, half))
                    && !near_track
                        .iter()
                        .any(|[a, b]| from_segment(at, *a, *b) < half + TRACK_CLEARANCE);
                let base = ground(Some(terrain), at);
                if free && sight.shows(at, base, reach(model)) {
                    models.push(ModelInput {
                        beside: Beside::Town { town },
                        model: Rc::clone(model),
                        at,
                        base,
                        along,
                    });
                }
            }
        }
        models
    }
}

/// How far a house keeps from a track's centre line, over its own half
/// diagonal: the track's half width and a little.
const TRACK_CLEARANCE: f64 = 8.0;

/// By `sqrt`, which gives the same bits everywhere; `hypot` may not.
fn length(a: [f64; 2]) -> f64 {
    (a[0] * a[0] + a[1] * a[1]).sqrt()
}

fn distance(a: WorldPoint, b: WorldPoint) -> f64 {
    length([a[0] - b[0], a[1] - b[1]])
}

/// How far `at` is from the segment `a → b`.
fn from_segment(at: WorldPoint, a: WorldPoint, b: WorldPoint) -> f64 {
    let step = [b[0] - a[0], b[1] - a[1]];
    let squared = step[0] * step[0] + step[1] * step[1];
    let part = if squared > 0.0 {
        (((at[0] - a[0]) * step[0] + (at[1] - a[1]) * step[1]) / squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    distance(at, [a[0] + step[0] * part, a[1] + step[1] * part])
}

/// Whether `at` lies within `margin` of a footprint's rectangle.
fn within(footprint: &FootprintInput, at: WorldPoint, margin: f64) -> bool {
    let x_axis = local_x_axis(footprint.heading);
    let offset = [at[0] - footprint.centre[0], at[1] - footprint.centre[1]];
    let x = offset[0] * x_axis[0] + offset[1] * x_axis[1];
    let y = offset[1] * x_axis[0] - offset[0] * x_axis[1];
    x.abs() <= footprint.half_extent[0] + margin && y.abs() <= footprint.half_extent[1] + margin
}

/// Whether the terrain cell under `at` is land at all four corners, so no
/// part of it is drawn as water.
fn dry(terrain: &TerrainLayer, at: WorldPoint) -> bool {
    let cell = CELL_UNITS as f64;
    let (col, row) = ((at[0] / cell).floor(), (at[1] / cell).floor());
    if !(col >= 0.0 && row >= 0.0) {
        return false;
    }
    let (col, row) = (col as usize, row as usize);
    col + 1 < terrain.cols && row + 1 < terrain.rows && terrain.wet(row, col) == [false; 2]
}

/// The side of a house's texture: its left half is the wall with one
/// window, its right half the roof.
const IMAGE_SIDE: usize = 16;

fn image(wall: [u8; 3], roof: [u8; 3]) -> Texture {
    let mut texels: Vec<[u8; 3]> = Vec::with_capacity(IMAGE_SIDE * IMAGE_SIDE);
    for y in 0..IMAGE_SIDE {
        for x in 0..IMAGE_SIDE {
            texels.push(if x >= IMAGE_SIDE / 2 {
                // Courses of tiles.
                if y % 4 == 3 {
                    roof.map(|channel| channel - channel / 5)
                } else {
                    roof
                }
            } else if (2..6).contains(&x) && (4..11).contains(&y) {
                WINDOW
            } else {
                wall
            });
        }
    }
    let mut levels = Vec::new();
    let mut side = IMAGE_SIDE;
    // Down to the image of one texel for the wall and one for the roof.
    loop {
        levels.push((
            side as u32,
            texels
                .iter()
                .flat_map(|[r, g, b]| [*r, *g, *b, 255])
                .collect(),
        ));
        if side == 2 {
            break;
        }
        side /= 2;
        texels = (0..side * side)
            .map(|index| {
                let (x, y) = (index % side * 2, index / side * 2);
                std::array::from_fn(|channel| {
                    let sum: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)]
                        .iter()
                        .map(|(dx, dy)| u32::from(texels[(y + dy) * side * 2 + x + dx][channel]))
                        .sum();
                    (sum / 4) as u8
                })
            })
            .collect();
    }
    Texture::new(levels).expect("halving sides of a power of two")
}

/// A plain gabled house: four walls with windows, two gables and a roof,
/// its ridge along local X.
fn authored(house: usize) -> Model {
    let [half_x, half_y] = HOUSE_HALF[house];
    let [eaves, ridge] = HOUSE_HEIGHTS[house];
    let [wall, roof] = HOUSE_COLOURS[house];
    let mut positions: Vec<[i64; 3]> = Vec::new();
    let mut faces: Vec<[u32; 3]> = Vec::new();
    let mut uv: Vec<[[i64; 2]; 3]> = Vec::new();
    // A polygon seen from outside with its corners counter-clockwise, and
    // where in the image each corner is, in fractions of it.
    let mut polygon = |corners: &[([f64; 3], [f64; 2])]| {
        let first = positions.len() as u32;
        positions.extend(corners.iter().map(|(corner, _)| corner.map(to_fixed)));
        for index in 1..corners.len() - 1 {
            faces.push([first, first + index as u32, first + index as u32 + 1]);
            uv.push([0, index, index + 1].map(|corner| {
                corners[corner]
                    .1
                    .map(|part| (part * TEXTURE_FIXED_PER_UNIT as f64) as i64)
            }));
        }
    };
    let plan = [
        [-half_x, -half_y],
        [half_x, -half_y],
        [half_x, half_y],
        [-half_x, half_y],
    ];
    for side in 0..4 {
        let (p, q) = (plan[side], plan[(side + 1) % 4]);
        // The footing repeats the wall's plain edge.
        polygon(&[
            ([p[0], p[1], -HOUSE_FOOTING], [0.0, 0.99]),
            ([q[0], q[1], -HOUSE_FOOTING], [0.06, 0.99]),
            ([q[0], q[1], 0.0], [0.06, 0.99]),
            ([p[0], p[1], 0.0], [0.0, 0.99]),
        ]);
        // Each half of a wall has a window.
        let middle = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
        for (from, to) in [(p, middle), (middle, q)] {
            polygon(&[
                ([from[0], from[1], 0.0], [0.0, 0.99]),
                ([to[0], to[1], 0.0], [0.49, 0.99]),
                ([to[0], to[1], eaves], [0.49, 0.0]),
                ([from[0], from[1], eaves], [0.0, 0.0]),
            ]);
        }
    }
    for (x, y) in [(half_x, half_y), (-half_x, -half_y)] {
        polygon(&[
            ([x, -y, eaves], [0.0, 0.99]),
            ([x, y, eaves], [0.06, 0.99]),
            ([x, 0.0, ridge], [0.03, 0.9]),
        ]);
        // The slope over this side, from one gable to the other.
        polygon(&[
            ([-x, -y, eaves], [0.51, 0.99]),
            ([x, -y, eaves], [0.99, 0.99]),
            ([x, 0.0, ridge], [0.99, 0.0]),
            ([-x, 0.0, ridge], [0.51, 0.0]),
        ]);
    }
    Model::new(positions, faces, uv, Rc::new(image(wall, roof))).expect("the authored house")
}

#[cfg(test)]
mod cleared {
    use super::*;
    use client_core::scene::{Extent, Orientation, SavedPieceInput};

    #[test]
    fn no_tree_on_a_track_or_in_a_house_and_all_others_stay() {
        let input = SceneInput {
            saved_track: vec![SavedPieceInput {
                slot: 1,
                corners: [
                    [1000.0, 0.0],
                    [1010.0, 0.0],
                    [1010.0, 300.0],
                    [1000.0, 300.0],
                ],
            }],
            footprints: vec![FootprintInput {
                slot: 2,
                kind: BuildingKind::Building,
                centre: [-500.0, 400.0],
                heading: std::f64::consts::FRAC_PI_4,
                half_extent: [100.0, 10.0],
                orientation: Orientation::Declared,
                extent: Extent::Declared,
            }],
            ..SceneInput::default()
        };
        let cleared = Cleared::of(&input);
        // The quarters with their middles at 989 and 1035 east are within 52 units of the
        // track, those at 943 and 1081 are not; to the north 345 is the last.
        assert!(cleared.has([967.0, 150.0]) && cleared.has([1057.0, 299.0]));
        assert!(!cleared.has([965.0, 150.0]) && !cleared.has([1059.0, 150.0]));
        assert!(cleared.has([1005.0, 367.0]) && !cleared.has([1005.0, 369.0]));
        // The house lies slantwise, its long axis to the south east.
        assert!(cleared.has([-440.0, 340.0]) && cleared.has([-560.0, 460.0]));
        assert!(!cleared.has([-440.0, 460.0]) && !cleared.has([-500.0, 440.0]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::bridge::{RailPoint, Raised};

    fn kind(particle: &str) -> Emitter {
        Emitter {
            name: String::new(),
            particle: particle.to_string(),
            colours: [[200; 3], [0; 3]],
            sizes: [4.0, 8.0],
            life: 9.0,
            each: 0.5,
            dense: 0.8,
            speed: [1.0, 0.0, 2.0],
            spread: [0.5; 3],
            later: None,
            about: 0.0,
            falls: particle == "steam",
            gathers: false,
            fades: Fades::Late,
            changes: particle == "smoke",
            turns: true,
        }
    }

    /// Earth and smoke are where the model is, turned as it is.
    #[test]
    fn earth_and_smoke_go_with_the_building() {
        let texture = Texture::new(vec![(1, vec![255; 4])]).expect("a texture");
        let steps = |place: [i64; 3]| place.map(|part| part * FIXED_PER_UNIT);
        let positions = [[-10, -20, 0], [30, -20, 0], [30, 40, 50]]
            .map(steps)
            .to_vec();
        let model = Model::new(positions, vec![[0, 1, 2]], vec![[[0, 0]; 3]], texture);
        let model = Rc::new(model.expect("a model"));
        let chimneys = ["smoke", "steam"].map(|particle| Chimney {
            place: [30.0, 40.0, 50.0],
            kind: kind(particle),
        });
        let later = Fittings {
            chimneys: chimneys[..1].to_vec(),
            ..Fittings::default()
        };
        let fittings = Fittings {
            chimneys: chimneys.to_vec(),
            parts: vec![Fitting {
                model: Rc::clone(&model),
                part: 1,
                hub: [0.0; 3],
                works: Rc::default(),
                swings: None,
            }],
            later: Some((Rc::clone(&model), Box::new(later))),
            ..Fittings::default()
        };
        let models = BuildingModels::new([("mill".to_string(), Rc::clone(&model))], None)
            .with_fittings(vec![(Rc::clone(&model), fittings)]);
        let smoke =
            |one: &ModelInput| About::of(std::slice::from_ref(one), &models, &|_| false).smoke;
        let mut input = ModelInput {
            beside: Beside::Footprint { slot: 1 },
            model,
            at: [1000.0, 2000.0],
            base: 7.0,
            along: [0.0, 1.0],
        };
        let one = worn(std::slice::from_ref(&input))[0];
        assert_eq!(one.at, [1010.0, 2010.0]);
        assert_eq!(one.half, [20.0 + WORN, 30.0 + WORN]);
        let all = smoke(&input);
        assert_eq!(all[0].at, [1030.0, 57.0, 2040.0]);
        assert_eq!((all[0].speed, all[0].life), ([1.0, 2.0, 0.0], 9.0));
        assert_eq!(
            (all[0].puffs, all[0].pull, all[1].pull > 3.0),
            (18, 0.0, true)
        );
        assert_eq!(all[0].colours, [[200; 3], [0; 3]]);
        assert!(all[1].picture == gpu3d::Puff::Steam && all[1].colours == [[200; 3]; 2]);
        // What was north goes east: the right hand of that is south.
        input.along = [2.0, 0.0];
        let turned = smoke(&input);
        assert_eq!(turned[0].at, [1040.0, 57.0, 1970.0]);
        assert_eq!(turned[0].speed, [0.0, 2.0, -1.0], "its way turns too");
        assert_eq!(worn(std::slice::from_ref(&input))[0].at, [1010.0, 1990.0]);
        input.along = [0.0, 0.0];
        assert!(worn(std::slice::from_ref(&input)).is_empty());
        assert!(smoke(&input).is_empty());
        // What is built on later has its own smoke, and the part that stands still is there.
        input.along = [0.0, 1.0];
        let all = About::of(&[input], &models, &|slot| slot == 1);
        assert_eq!(
            (all.smoke.len(), all.things.len(), all.parts.len()),
            (3, 2, 0)
        );
    }

    #[test]
    fn a_wreck_burns_at_three_places_and_a_breakdown_at_one() {
        let texture = Texture::new(vec![(1, vec![255; 4])]).expect("a texture");
        let positions = [[-5, -50, 0], [5, -50, 0], [0, 50, 20]]
            .map(|at| at.map(|part: i64| part * FIXED_PER_UNIT))
            .to_vec();
        let model = Model::new(positions, vec![[0, 1, 2]], vec![[[0, 0]; 3]], texture);
        let one = ModelInput {
            beside: Beside::Train { id: 1 },
            model: Rc::new(model.expect("a model")),
            at: [1000.0, 2000.0],
            base: 7.0,
            along: [0.0, 1.0],
        };
        let names = ["BrokenDown_Steam", "Crash_SmokeA", "FlamespoutB", "Other"];
        let kinds = names.map(|name| Emitter {
            name: name.to_string(),
            ..kind("smoke")
        });
        let wreck = mishap_on(&one, &kinds, true);
        let along: Vec<f64> = wreck.iter().map(|one| one.at[2]).collect();
        let [first, middle, last] = [1963.0, 2000.0, 2037.0];
        assert_eq!(
            along,
            [first, first, first, middle, middle, middle, last, last, last]
        );
        assert_eq!(wreck[0].sizes, [4.0, 8.0].map(|size| size * 50.0 * LARGE));
        let down = mishap_on(&one, &kinds, false);
        assert_eq!((down.len(), down[0].at), (1, [1000.0, 15.0, middle]));
    }

    #[test]
    fn a_field_begins_at_its_first_cell_and_the_highest_bit() {
        let mut rows = [0; 8];
        (rows[0], rows[7]) = (0b1000_0001, 0b0100_0000);
        let field = Sown {
            first: [10, 20],
            rows,
            crop: "wheat1".to_string(),
        };
        let cells: Vec<_> = field.cells().collect();
        assert_eq!(cells, [[10, 20], [17, 20], [11, 27]]);
    }

    fn post() -> Rc<Model> {
        let texture = Texture::new(vec![(1, vec![255; 4])]).expect("a texture");
        let positions = [[0, 0, 0], [1, 0, 0], [0, 1, 0]].map(|at| at.map(|v| v * FIXED_PER_UNIT));
        let model = Model::new(
            positions.to_vec(),
            vec![[0, 1, 2]],
            vec![[[0, 0]; 3]],
            texture,
        );
        Rc::new(model.expect("a model"))
    }

    /// A mouth opens outward at either end, and between them the pieces follow the line.
    #[test]
    fn a_tunnel_has_a_mouth_at_either_end() {
        let models = [post(), post()];
        let point = |along: f64| engine::bridge::RailPoint {
            at: [100.0 + along, 50.0],
            along,
            height: 20.0 + along / 10.0,
        };
        let raised = Raised {
            bridge: Some(BridgeKind::Tunnel),
            points: vec![point(0.0), point(4.0 * PIECE)],
        };
        let beside = Beside::Bridge { path: 0, span: 0 };
        let all = tunnel(&raised, &models, beside, None);
        assert_eq!(all.len(), 4);
        for (nth, one) in all.iter().enumerate() {
            let mouth = nth == 0 || nth == 3;
            assert!(
                Rc::ptr_eq(&one.model, &models[usize::from(!mouth)]),
                "{nth}"
            );
            let along = PIECE * (nth as f64 + 0.5);
            assert!((one.at[0] - 100.0 - along).abs() < 1e-6);
            assert!((one.base - 20.0 - along / 10.0).abs() < 1e-6);
            assert_eq!(one.along[0], if nth == 3 { -1.0 } else { 1.0 });
        }
    }

    fn wired(points: &[WorldPoint], leg: impl Fn(usize) -> (bool, Under)) -> Wired<'_> {
        let one = |nth| {
            let (electric, on) = leg(nth);
            WiredLeg {
                electric,
                on,
                double: false,
                begins: true,
            }
        };
        Wired {
            points,
            heights: vec![5.0; points.len()],
            legs: (0..points.len() - 1).map(one).collect(),
        }
    }

    /// Masts stand at either end of the wire and on every sixth piece, on the left of the way
    /// that a player drew the line, and on no bridge.
    #[test]
    fn masts_stand_as_in_the_original() {
        let models = BridgeModels {
            masts: Some([post(), post()]),
            ..BridgeModels::default()
        };
        let straight: Vec<WorldPoint> = (0..=20).map(|at| [f64::from(at) * PIECE, 0.0]).collect();
        let stand = |leg: &dyn Fn(usize) -> (bool, Under), saved: &SavedPieces, way: f64| {
            let all = masts(&wired(&straight, leg), saved, &models, None);
            all.into_iter()
                .map(|one| {
                    assert_eq!((one.along, one.base), ([way, 0.0], 5.0));
                    let first = Rc::ptr_eq(&one.model, &models.masts.as_ref().unwrap()[1]);
                    ((one.at[0] / PIECE - 0.5).round() as usize, first)
                })
                .collect::<Vec<_>>()
        };
        // Counted from its end, which is its first piece.
        let none = SavedPieces::default();
        let whole = stand(&|_| (true, Under::Ground), &none, 1.0);
        let last = |nth| (nth, false);
        assert_eq!(whole, [last(0), last(1), last(7), last(13), (19, true)]);
        let later = stand(&|leg| (leg >= 9, Under::Ground), &none, 1.0);
        assert_eq!(later, [last(9), last(13), (19, true)]);
        let under = |leg| {
            if leg == 13 {
                Under::Bridge
            } else {
                Under::Ground
            }
        };
        assert_eq!(stand(&|leg| (true, under(leg)), &none, 1.0).len(), 4);
        assert!(stand(&|_| (false, Under::Ground), &none, 1.0).is_empty());

        // Pieces of a file have their own way and their own numbers, and one that goes on into
        // another line has no mast at that end.
        let mut saved = SavedPieces::default();
        for nth in 0..20u32 {
            let middle = [(f64::from(nth) + 0.5) * PIECE, 3.0];
            let one = SavedPiece {
                middle,
                way: [PIECE, 0.0],
                number: nth + 100,
                electric: false,
                mast: (nth == 5).then_some(true),
                linked: [true, nth < 19],
            };
            saved
                .0
                .entry(square(middle, PIECES_APART))
                .or_default()
                .push(one);
        }
        let there = stand(&|_| (true, Under::Ground), &saved, -1.0);
        assert_eq!(there, [last(2), last(8), last(14), last(19)]);
        // Those that had a wire have the masts that the file says.
        let pieces = saved.0.values_mut().flatten();
        pieces.for_each(|one| one.electric = true);
        let there = stand(&|_| (true, Under::Ground), &saved, -1.0);
        assert_eq!(there, [(5, true)]);
    }

    /// A map's own masts, by its file.
    #[test]
    fn the_masts_of_japan_are_in_its_map() {
        let Some(home) = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from) else {
            eprintln!("RT3_HOME unset; skipping the masts of a map");
            return;
        };
        let map = home.join("maps").join("Japan Trembles.gmp");
        let bytes = std::fs::read(map).expect("the map");
        let track = rt3_kit::rail::track(&bytes).expect("its track");
        let masts = rt3_kit::rail::track_masts(&track).expect("its masts");
        assert_eq!(masts.len(), 264);
        assert_eq!(masts.values().filter(|first| **first).count(), 62);
        // By Fuji, three close together.
        let three = [366, 522, 647].map(|piece| masts.get(&piece).copied());
        assert_eq!(three, [Some(false), Some(false), Some(true)]);
        let pieces = rt3_kit::standing::read(&bytes).expect("what stands").pieces;
        let saved = SavedPieces::new(&pieces, &masts);
        let one = saved.at([17_485.0, 4_843.0]).expect("the first of them");
        assert!((one.number, one.mast, one.electric) == (366, Some(false), true));
    }

    /// The colours of the original's track while one lays some.
    #[test]
    fn track_is_tinted_by_its_grade_and_its_kind() {
        let part = |draft, others, rise: f64| raster3d::Stretch {
            draft,
            others,
            double: false,
            ends: [[0.0, 10.0, 0.0], [0.0, 10.0 + rise, PIECE]],
        };
        let mut wired = WiredAt::default();
        let grade = |rise| tint(&part(true, false, rise), &wired);
        assert_eq!(grade(0.0), [0, 153, 0], "level");
        // Both full there, to a step.
        let [red, green, blue] = grade(3.0 / 0.509_28);
        assert!(red >= 254 && green >= 254 && blue == 0, "3 % as shown");
        assert_eq!(grade(-20.0), [153, 0, 0], "beyond 6 %, down too");
        assert_eq!(tint(&part(false, false, 5.0), &wired), [0, 0, 0x5f]);
        assert_eq!(tint(&part(false, true, 5.0), &wired), [0xdf, 0x6f, 0x6f]);
        wired.add([0.0, 0.0], [0.0, 30.0], true);
        wired.add([25.0, 0.0], [25.0, 30.0], false);
        assert_eq!(tint(&part(false, false, 0.0), &wired), [0x5f, 0x5f, 0xdf]);
    }

    /// What is being drawn has its wire already, in pieces of the usual length.
    #[test]
    fn a_draft_has_its_wire_too() {
        let path = PlayerPathInput {
            path: 0,
            points: vec![[0.0, 0.0], [50.0, 0.0], [50.0, 120.0]],
            grades: Vec::new(),
            raised: Vec::new(),
            double: vec![[0.0, 60.0]],
        };
        let (points, heights, legs) = drafted(&path, None);
        assert_eq!((points.len(), heights.len(), legs.len()), (7, 7, 6));
        assert_eq!((points[0], points[6]), ([0.0, 0.0], [50.0, 120.0]));
        assert!((points[2][0] - 50.0).abs() < 1e-9 && (points[2][1] - 16.6).abs() < 1e-6);
        assert!(legs
            .iter()
            .all(|leg| leg.electric && leg.on == Under::Ground));
        assert_eq!(legs.iter().filter(|leg| leg.double).count(), 2);
        let nothing = PlayerPathInput {
            points: Vec::new(),
            ..path
        };
        assert!(drafted(&nothing, None).2.is_empty());
    }

    /// The wire hangs over the track and over a bridge, and is in no tunnel.
    #[test]
    fn a_wire_goes_where_the_track_is_electric() {
        let points: Vec<WorldPoint> = (0..=6).map(|at| [f64::from(at) * PIECE, 0.0]).collect();
        let on = [
            Under::Ground,
            Under::Bridge,
            Under::Bridge,
            Under::Ground,
            Under::Tunnel,
            Under::Ground,
        ];
        let strips = wires(&wired(&points, |leg| (leg < 5, on[leg])), None);
        assert_eq!(strips.len(), 8, "two faces on each of four legs");
        for strip in &strips {
            assert_eq!(strip.layer, raster3d::Layer::Wire);
            for (place, on) in strip.corners.iter().zip(strip.on) {
                let [_, high, z] = place.map(|part| part as f64 / FIXED_PER_UNIT as f64);
                let wire = usize::from(on[0] > 0.2);
                assert!((high - 5.0 - WIRES[wire]).abs() < 0.1 && z == 0.0);
            }
        }
        assert!(wires(&wired(&points, |_| (false, Under::Ground)), None).is_empty());
    }

    /// A lamp is on its building, turned as that is, and its cone goes where it says.
    #[test]
    fn lamps_go_with_the_building() {
        let texture = Texture::new(vec![(1, vec![255; 4])]).expect("a texture");
        let positions = [[0, 0, 0], [1, 0, 0], [0, 1, 0]].map(|at| at.map(|v| v * FIXED_PER_UNIT));
        let model = Model::new(
            positions.to_vec(),
            vec![[0, 1, 2]],
            vec![[[0, 0]; 3]],
            texture,
        );
        let input = ModelInput {
            beside: Beside::Footprint { slot: 1 },
            model: Rc::new(model.expect("a model")),
            at: [1000.0, 2000.0],
            base: 5.0,
            // What was north goes east, and its right hand is south.
            along: [3.0, 0.0],
        };
        let light = |trailing| Light {
            kind: 1,
            values: [40.0, 50.0, 0.8, 1.0, 0.9, 0.5],
            position: [10.0, 20.0, 30.0],
            trailing,
        };
        let all = lamps_on(&input, &[light(None), light(Some([10.0, 60.0, 0.0]))]);
        assert_eq!(all[0].at, [1020.0, 35.0, 1990.0]);
        assert_eq!(all[0].cone, None);
        assert!((all[0].strength - 0.8).abs() < 1e-6 && all[0].colour[0] == 1.0);
        let (to, wide) = all[1].cone.expect("a cone");
        assert_eq!(to, [40.0, -30.0, 0.0]);
        // 45 degrees over 50 units.
        assert!((wide - 41.4).abs() < 0.1, "{wide}");
    }

    /// Every vehicle stands on a cut line where it stood on the whole one.
    #[test]
    fn a_train_stands_where_it_stood_on_the_piece_of_its_line() {
        let line: Vec<WorldPoint> = (0..400)
            .map(|nth| f64::from(nth) * 25.0)
            .map(|at| [at, 60.0 * (at / 300.0).sin()])
            .collect();
        for head in [3.0, 90.0, 700.0, 4_000.0, 9_990.0] {
            let whole = TrainInput {
                id: 1,
                centre_line: line.clone(),
                fraction: 0.0,
                head_distance: Some(head),
                vehicles: 7,
                lengths: vec![40.0; 7],
                fallback: None,
            };
            let mut cut = whole.clone();
            cut_to_the_train(&mut cut);
            assert!(cut.centre_line.len() < 45, "{}", cut.centre_line.len());
            let (all, few) = (vehicles_of(&whole), vehicles_of(&cut));
            assert_eq!(all.len(), few.len(), "at {head}");
            for (a, b) in all.iter().zip(&few) {
                for (p, q) in a.points.iter().zip(&b.points) {
                    assert!(distance(*p, *q) < 1e-6, "{p:?} and {q:?} at {head}");
                }
                let poses = [(a, &whole), (b, &cut)].map(|(vehicle, train)| {
                    vehicle.pose_at(&train.centre_line, 12.0).expect("on it")
                });
                assert!(distance(poses[0].0, poses[1].0) < 1e-6, "at {head}");
            }
        }
    }

    /// The boxes leave nothing out: every place near raised track, on it, on its second lane
    /// or off it has the height that a search of all has.
    #[test]
    fn raised_track_is_found_by_its_box_as_by_a_search_of_all() {
        let stretch = |x: f64, z: f64, height: f64| Raised {
            bridge: None,
            points: (0..6)
                .map(|nth| RailPoint {
                    at: [x + 30.0 * f64::from(nth), z + 12.0 * f64::from(nth)],
                    along: 32.0 * f64::from(nth),
                    height: height + 2.0 * f64::from(nth),
                })
                .collect(),
        };
        let line = |raised, double| PlayerPathInput {
            path: 0,
            points: Vec::new(),
            grades: Vec::new(),
            raised,
            double,
        };
        let two = vec![stretch(0.0, 0.0, 50.0), stretch(400.0, 0.0, 80.0)];
        let tracks = [
            line(two, vec![[0.0, 99.0]]),
            line(vec![stretch(60.0, 40.0, 90.0)], Vec::new()),
            line(Vec::new(), Vec::new()),
        ];
        let boxes = RaisedBoxes::of(&tracks);
        let mut on = 0;
        for x in -10..310 {
            for z in -10..60 {
                let at = [f64::from(x) * 2.0, f64::from(z) * 2.0];
                let found = boxes.height(at);
                assert_eq!(found, raised_height(&tracks, at), "{at:?}");
                on += usize::from(found.is_some());
            }
        }
        assert!(on > 500, "{on}");
    }
}
