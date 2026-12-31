//! The declared track model a player's path is validated against (milestone
//! 9, claims C2 and C5; design `docs/m9-client-ui.md` section 4, *Supported
//! topology* and *Laying track*).
//!
//! Everything here is the engine's **declared** model, not the original's:
//! the original's grade, curvature and snapping rules are not recovered
//! (gaps G4 and G8). The thresholds are declared constants. The client core
//! drafts paths against the same rules, and the session re-validates every
//! [`BuildTrackPath`] it applies, so a replayed log is checked again.

use rt3_kit::trade::BuildBars;
use std::sync::Arc;

use rt3_kit::terrain::HeightGrid;
use rt3_kit::trees::Trees;

use crate::bridge::BridgeKind;
use crate::exact::Angles;
use crate::freight::{Covered, HALF_TRACK};
use crate::laying::{self, As, Crossing, Deck, Laying};
use crate::orders::{BUILD_STEP_UNITS, MAX_TRACK_LENGTH, MIN_TRACK_LENGTH};
use crate::pieces::Factors;
use crate::prices::{afford, Funds, Shortfall};
use crate::standing::{Carrier, Line as StandingLine, Piece, Railway};
use crate::territory::{piece_middles, NoRights, Rights};

mod double;
mod lines;
mod merged;
pub mod shared;
mod takedown;

pub use double::Laid;
pub(crate) use double::Second;
pub(crate) use takedown::BuildKind;
pub use takedown::{Pieces, Stretch};

/// A point in world units on the ground plane: `[x, z]`.
pub type WorldPoint = [f64; 2];

/// World units per terrain cell: the decoded grid spacing (`x / 92` is the
/// fractional column and `z / 92` the fractional row,
/// `docs/evidence/gmp-cities-v1.md`, *Position on the terrain grid*).
pub const TERRAIN_CELL_UNITS: f64 = 92.0;

/// Declared: a free end of an order this close to existing track or to a
/// target, in world units, is on it (the client core would have snapped
/// there). Joins themselves are exact: the client core puts a joined end on
/// its target, and the order's text round-trips the coordinates exactly.
pub const CONTACT_TOLERANCE: f64 = 1e-6;

/// Distance between two world points.
pub fn distance(a: WorldPoint, b: WorldPoint) -> f64 {
    crate::exact::hypot(a[0] - b[0], a[1] - b[1])
}

/// The length of a polyline, in world units.
pub fn path_length(points: &[WorldPoint]) -> f64 {
    points
        .windows(2)
        .map(|pair| distance(pair[0], pair[1]))
        .sum()
}

/// Declared: the sharpest turn allowed at a vertex, in degrees.
pub const MAX_TURN_DEGREES: f64 = 45.0;
/// The grade that is shown, in percent, of a slope of one: rise over run. The original counts
/// 0.50928 for each unit that a piece of 33.3 rises (`0x0048a790`), so 6 % is a slope of 0.35.
pub const SHOWN_GRADE: f64 = 0.509_28 * 100.0 / 3.0;

/// What a slope, rise over run, is as a grade that is shown.
pub fn shown_grade(slope: f64) -> f64 {
    slope * SHOWN_GRADE
}

/// The slope from which on the original's colour of a grade is all red, 6 % as shown. A grade
/// is measured, shown and
/// banded, and never refused (milestone 10, claim C6: the original's track
/// tool has no message for grade, `docs/evidence/track-refusals-v1.md`).
pub const RED_GRADE: f64 = 6.0 / SHOWN_GRADE;
/// Slopes up to this are drawn green, above it yellow, and red above [`RED_GRADE`]: 3 % as
/// shown, where the original's colour is yellow.
pub const EASY_GRADE: f64 = 3.0 / SHOWN_GRADE;

/// Declared: a branch, or a path that closes a loop, may lie on track that is
/// there for this many world units in all, near where it leaves it.
pub const MOST_ON_TRACK: f64 = 100.0;

/// Declared: a path that ends within this of another company's track ends on it: a bed's
/// width.
pub const BESIDE_OTHERS: f64 = 12.0;

/// Where a provenance label comes from (design, *Provenance labels*).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provenance {
    /// Corroborated by independent evidence (C1).
    Corroborated,
    /// The engine's declared choice, drawn with the `declared` tag.
    Declared,
}

/// A building footprint polygon in world units, for the crossing check.
#[derive(Debug, Clone, PartialEq)]
pub struct Footprint {
    pub slot: usize,
    pub building_type: String,
    pub provenance: Provenance,
    /// Corners in order around the polygon.
    pub polygon: Vec<WorldPoint>,
}

/// What a point near a click can be, as the world reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetKind {
    /// A piece of degree one at the end of chain `chain`.
    ChainEnd { piece: usize, chain: usize },
    /// A piece inside chain `chain`; not a target, but an end there is
    /// refused (`JunctionUnsupported`).
    InteriorPiece { piece: usize, chain: usize },
    /// Connection point `point` (0 or 1) of a station with no attached
    /// track.
    StationPoint { station: usize, point: u8 },
}

/// Declared: the building type of every station a player builds
/// (milestone 10, claim C5). The original's station buildings come in
/// several styles and sizes; this release builds the small clapboard one,
/// which is also the model the 3D view draws when a type has none of its
/// own.
pub const STATION_TYPE: &str = "ClpbrdStationSml";

/// Declared: the half extents of a built station along its local X (the
/// track axis) and Z, in world units. They are the half extents of the
/// obstacle samples of `ClpbrdStationSml.bty`'s footprint grid at the
/// declared scale of [`crate::site::SAMPLE_UNITS`] (34.5 by 30.67), so a
/// built station is as large as a saved one of its type.
pub const STATION_HALF_EXTENT: [f64; 2] = [34.5, 92.0 / 3.0];

/// Declared (design section 4): a station's connection points lie on its
/// axis, this far past the footprint's half length, in world units.
pub const STATION_POINT_OFFSET: f64 = 8.0;

/// Declared: a station serves a city whose marker lies within this many
/// world units of its centre (four terrain cells).
pub const STATION_CATCHMENT: f64 = 4.0 * TERRAIN_CELL_UNITS;

/// A station's footprint polygon: the declared rectangle about `at`, turned
/// by `heading`.
pub fn station_polygon(at: WorldPoint, heading: f64) -> Vec<WorldPoint> {
    station_polygon_by(Angles::Rounded, at, heading)
}

/// The same by a game's own angles, as the others with this ending.
pub(crate) fn station_polygon_by(angles: Angles, at: WorldPoint, heading: f64) -> Vec<WorldPoint> {
    crate::site::rectangle_by(angles, at, heading, STATION_HALF_EXTENT)
}

/// A station's two connection points, on its axis: point 0 behind the
/// centre, point 1 ahead of it, as the footprint's local X runs.
pub fn station_points(at: WorldPoint, heading: f64) -> [WorldPoint; 2] {
    station_points_by(Angles::Rounded, at, heading)
}

pub(crate) fn station_points_by(angles: Angles, at: WorldPoint, heading: f64) -> [WorldPoint; 2] {
    let (sin, cos) = angles.sin_cos(heading);
    let reach = STATION_HALF_EXTENT[0] + STATION_POINT_OFFSET;
    [-reach, reach].map(|along| [at[0] + along * cos, at[1] - along * sin])
}

/// A station's own track lies this far from the building's centre along its
/// local Z: the mean of the 15 saved `ClpbrdStationSml` joins, which hold 49.81
/// to 49.92 (`docs/evidence/rail-v1.md`, *Station buildings*).
pub const STATION_TRACK_OFFSET: f64 = 49.87;

/// Declared: half the length of a station's own track. The track lane of
/// `ClpbrdStationSml.bty`'s footprint grid is 125 samples long, which is 239.6
/// units at [`crate::site::SAMPLE_UNITS`].
pub const STATION_TRACK_HALF_LENGTH: f64 = 120.0;

/// The track a trackside station brings along: a straight line beside the
/// building, parallel to its local X. The middle point is where a train
/// stops; either end takes the player's track.
pub fn station_track(at: WorldPoint, heading: f64) -> [WorldPoint; 3] {
    station_track_by(Angles::Rounded, at, heading)
}

pub(crate) fn station_track_by(angles: Angles, at: WorldPoint, heading: f64) -> [WorldPoint; 3] {
    let (sin, cos) = angles.sin_cos(heading);
    let middle = [
        at[0] + STATION_TRACK_OFFSET * sin,
        at[1] + STATION_TRACK_OFFSET * cos,
    ];
    [-STATION_TRACK_HALF_LENGTH, 0.0, STATION_TRACK_HALF_LENGTH]
        .map(|along| [middle[0] + along * cos, middle[1] - along * sin])
}

/// Why a `BuildStation` is refused, in the order [`check_station`] checks.
#[derive(Debug, Clone, PartialEq)]
pub enum StationRefusal {
    /// The point or the heading is not a finite number.
    BadPlacement,
    /// A corner of the footprint or a connection point is off the map.
    OutsideMap,
    /// The centre, a corner or a connection point is in water by the
    /// declared point rule.
    InWater,
    /// The footprint overlaps a building's declared footprint.
    OverlapsBuilding { slot: usize, building_type: String },
    /// The footprint overlaps another station's.
    OverlapsStation { slot: usize },
    /// A trackside station's building or track lies across built track.
    OverlapsTrack { path: usize },
    /// The station's building or track lies across another company's track.
    OverlapsOthersTrack { owner: String },
    /// A station on track names no point of a path, or one at its very end.
    /// The client core never drafts one; a log can hold one.
    NotOnTrack,
    /// A station, a service building or a junction is too near on the track for a tower
    /// or a shed.
    NearAnother,
    /// The track or the ground is too steep for a tower.
    TooSteep,
    /// The game has no towers and sheds to build: every station serves its trains.
    NoServices,
    /// The track there is on a bridge, or on the ramp to one.
    TrackRaised,
    /// The company has no rights in the territory there.
    NoRights(NoRights),
    /// The scenario lets the company lay fewer pieces than the station's own track takes.
    NoTrackLeft { needed: usize, left: usize },
    /// The scenario wants all track to join what the company owns, and a station off its
    /// track brings track that does not.
    MustJoin,
    /// The scenario lets nobody build stations.
    Barred,
    /// The company has no such station to make larger.
    NoSuchStation { station: usize },
    /// A station is made larger, and never smaller or as it is.
    NotLarger,
    /// The company cannot pay for it. Only in a game with costs.
    TooExpensive(Shortfall),
}

impl StationRefusal {
    /// The reason's name, as the message area shows it.
    pub fn name(&self) -> &'static str {
        match self {
            StationRefusal::BadPlacement => "StationBadPlacement",
            StationRefusal::OutsideMap => "StationOutsideMap",
            StationRefusal::InWater => "StationInWater",
            StationRefusal::OverlapsBuilding { .. } => "StationOverlapsBuilding",
            StationRefusal::OverlapsStation { .. } => "StationOverlapsStation",
            StationRefusal::OverlapsTrack { .. } => "StationOverlapsTrack",
            StationRefusal::OverlapsOthersTrack { .. } => "StationOverlapsOthersTrack",
            StationRefusal::NotOnTrack => "StationNotOnTrack",
            StationRefusal::NearAnother => "StationNearAnother",
            StationRefusal::TooSteep => "StationTooSteep",
            StationRefusal::NoServices => "StationNoServices",
            StationRefusal::TrackRaised => "StationTrackRaised",
            StationRefusal::NoRights(_) => "StationNoRights",
            StationRefusal::NoTrackLeft { .. } => "StationNoTrackLeft",
            StationRefusal::MustJoin => "StationMustJoin",
            StationRefusal::Barred => "StationBarred",
            StationRefusal::NoSuchStation { .. } => "StationNoSuchStation",
            StationRefusal::NotLarger => "StationNotLarger",
            StationRefusal::TooExpensive(_) => "StationTooExpensive",
        }
    }
}

/// Whether two polygons share a point: an edge of one touches an edge of
/// the other, or one lies inside the other.
pub fn polygons_overlap(a: &[WorldPoint], b: &[WorldPoint]) -> bool {
    let (n, m) = (a.len(), b.len());
    (0..n).any(|i| (0..m).any(|j| segments_intersect(a[i], a[(i + 1) % n], b[j], b[(j + 1) % m])))
        || a.first().is_some_and(|p| inside_polygon(*p, b))
        || b.first().is_some_and(|p| inside_polygon(*p, a))
}

/// Checks a station at `at` turned by `heading` as the session applies the
/// order, against the world's map, water and footprints (the buildings and
/// the stations already built, which a session lists as footprints). The
/// water rule is the declared point rule at the centre, the four corners and
/// both connection points.
pub fn check_station(
    world: &dyn TrackWorld,
    at: WorldPoint,
    heading: f64,
) -> Result<(), StationRefusal> {
    allows_stations(world)?;
    let points = station_points_by(world.angles(), at, heading);
    check_site(world, at, heading, &points, &[])?;
    if world.build_bars().apart {
        return Err(StationRefusal::MustJoin);
    }
    pay_station(world)
}

/// The first rule of a station and of what serves trains.
pub(crate) fn allows_stations(world: &dyn TrackWorld) -> Result<(), StationRefusal> {
    match world.build_bars().stations {
        true => Err(StationRefusal::Barred),
        false => Ok(()),
    }
}

/// The last rule of a station: a site is judged before its price.
fn pay_station(world: &dyn TrackWorld) -> Result<(), StationRefusal> {
    match world.funds() {
        Some(funds) => afford(funds.station, funds.cash).map_err(StationRefusal::TooExpensive),
        None => Ok(()),
    }
}

/// Checks a trackside station: the rules of [`check_station`] with the
/// station's own track in place of the connection points. The track must be
/// on the map and out of water at its middle and both ends, and must cross no
/// footprint; neither it nor the building may lie across track of `network`.
pub fn check_trackside_station(
    world: &dyn TrackWorld,
    network: &Network,
    at: WorldPoint,
    heading: f64,
) -> Result<(), StationRefusal> {
    allows_stations(world)?;
    let track = station_track_by(world.angles(), at, heading);
    check_site(world, at, heading, &track, &track)?;
    let polygon = station_polygon_by(world.angles(), at, heading);
    let across = |a: WorldPoint, b: WorldPoint| {
        segment_crosses_polygon(a, b, &polygon) || segments_intersect(a, b, track[0], track[2])
    };
    if let Some(path) = network.crossed_on_the_surface(across) {
        return Err(StationRefusal::OverlapsTrack { path });
    }
    if world.build_bars().apart {
        return Err(StationRefusal::MustJoin);
    }
    let needed = pieces_of(&track);
    if let Some(left) = world.track_left().filter(|left| *left < needed) {
        return Err(StationRefusal::NoTrackLeft { needed, left });
    }
    pay_station(world)
}

/// The original's pieces of track that make up a line.
pub(crate) fn pieces_of(line: &[WorldPoint]) -> usize {
    (path_length(line) / crate::bridge::PIECE).ceil() as usize
}

/// The rules both kinds of station share: `points` are probed for the map
/// and water beside the building, and `track` may cross no footprint.
fn check_site(
    world: &dyn TrackWorld,
    at: WorldPoint,
    heading: f64,
    points: &[WorldPoint],
    track: &[WorldPoint],
) -> Result<(), StationRefusal> {
    if !at.iter().all(|value| value.is_finite()) || !heading.is_finite() {
        return Err(StationRefusal::BadPlacement);
    }
    let polygon = station_polygon_by(world.angles(), at, heading);
    let probes: Vec<WorldPoint> = std::iter::once(at)
        .chain(polygon.iter().copied())
        .chain(points.iter().copied())
        .collect();
    if probes.iter().any(|point| !world.inside_map(*point)) {
        return Err(StationRefusal::OutsideMap);
    }
    if probes.iter().any(|point| world.is_water(*point)) {
        return Err(StationRefusal::InWater);
    }
    // The original asks at the building's place (`0x004197e0`) and, of the
    // track a station brings along, at each piece as of any other.
    let pieces = if track.len() > 1 {
        piece_middles(track)
    } else {
        Vec::new()
    };
    if let Some(table) = world.water_table() {
        // No shore in the cells about the building (`0x004499c0`), and no bridge under its
        // track (`0x00494240`).
        let wet = pieces.iter().any(|at| table.is_water(*at));
        if wet || table.is_shore_about(&polygon) {
            return Err(StationRefusal::InWater);
        }
    }
    if let Some(none) = std::iter::once(at)
        .chain(pieces)
        .find_map(|at| world.no_rights(at))
    {
        return Err(StationRefusal::NoRights(none));
    }
    if world.has_obstacles() {
        let building = building_under(&polygon, world);
        let building = building.or_else(|| building_in_the_way(track, world).map(|way| way.1));
        if let Some((slot, building_type)) = building {
            return Err(StationRefusal::OverlapsBuilding {
                slot,
                building_type,
            });
        }
    }
    for footprint in world.footprints() {
        let crossed = track
            .windows(2)
            .any(|pair| segment_crosses_polygon(pair[0], pair[1], &footprint.polygon));
        if crossed || polygons_overlap(&polygon, &footprint.polygon) {
            // A station this session built carries its id, at or above
            // BUILT_STATION_BASE; every other footprint is a building,
            // whatever its type is called (#325).
            return Err(if footprint.slot >= crate::session::BUILT_STATION_BASE {
                StationRefusal::OverlapsStation {
                    slot: footprint.slot,
                }
            } else {
                StationRefusal::OverlapsBuilding {
                    slot: footprint.slot,
                    building_type: footprint.building_type,
                }
            });
        }
    }
    let across = |a: WorldPoint, b: WorldPoint| {
        let mut own = track.windows(2);
        segment_crosses_polygon(a, b, &polygon)
            || own.any(|pair| segments_intersect(a, b, pair[0], pair[1]))
    };
    let whole: Vec<WorldPoint> = polygon.iter().chain(track).copied().collect();
    match crossed_owner(world, &whole, across) {
        Some(owner) => Err(StationRefusal::OverlapsOthersTrack { owner }),
        None => Ok(()),
    }
}

/// The buildings that a game drew are named in a refusal from this number on.
pub const DRAWN_BASE: usize = 300_000;

fn named((building, kind): (usize, &str)) -> (usize, String) {
    (DRAWN_BASE + building, kind.to_string())
}

/// The first building of those a game drew that a path would run over, and the path's
/// segment there. Asked as the original does at the far edge of each piece, on both sides,
/// and halfway along them (`0x0049ed16` to `0x0049ee22`); not in a tunnel.
fn building_in_the_way(
    points: &[WorldPoint],
    world: &dyn TrackWorld,
) -> Option<(usize, (usize, String))> {
    if points.len() < 2 || !world.has_obstacles() {
        return None;
    }
    let ends = crate::bridge::vertex_distances(points);
    let length = ends[ends.len() - 1];
    let count = (length / crate::bridge::PIECE).ceil();
    if !(count >= 1.0 && count.is_finite()) {
        return None;
    }
    let half = length / count / 2.0;
    let mut under = None;
    (1..=count as usize * 2).find_map(|nth| {
        let along = nth as f64 * half;
        let segment = ends[1..].partition_point(|end| *end < along);
        let segment = segment.min(points.len() - 2);
        let at = crate::bridge::point_at(points, &ends, along);
        let found = beside(at, points[segment], points[segment + 1], world)?;
        let tunnels = under.get_or_insert_with(|| {
            let raised = crate::bridge::raised(points, world).into_iter();
            let tunnels = raised.filter(|one| one.bridge == Some(BridgeKind::Tunnel));
            tunnels
                .map(|one| [one.from(), one.to()])
                .collect::<Vec<_>>()
        });
        let below = tunnels
            .iter()
            .any(|[from, to]| (*from..=*to).contains(&along));
        (!below).then(|| (segment, named(found)))
    })
}

/// The building under either edge of track at a place, that runs as from `a` to `b`.
fn beside(
    at: WorldPoint,
    a: WorldPoint,
    b: WorldPoint,
    world: &dyn TrackWorld,
) -> Option<(usize, &str)> {
    let long = distance(a, b);
    if long <= 0.0 {
        return None;
    }
    let side = [(a[1] - b[1]) / long, (b[0] - a[0]) / long].map(|part| part * HALF_TRACK);
    let left = world.building_at([at[0] + side[0], at[1] + side[1]]);
    left.or_else(|| world.building_at([at[0] - side[0], at[1] - side[1]]))
}

/// Whether some building that a game drew stands in the way of a straight stretch, for the
/// search of a way: whether its middle or either edge runs over any ground of one. A path is
/// asked at some places of these lines alone, so what passes here passes there.
pub(crate) fn is_built_over(a: WorldPoint, b: WorldPoint, world: &dyn TrackWorld) -> bool {
    let long = distance(a, b);
    if !world.has_obstacles() || long <= 0.0 {
        return false;
    }
    let side = [(a[1] - b[1]) / long, (b[0] - a[0]) / long];
    [-HALF_TRACK, 0.0, HALF_TRACK].into_iter().any(|aside| {
        let [from, to] = [a, b].map(|at| [at[0] + side[0] * aside, at[1] + side[1] * aside]);
        // Where the line goes from one quarter of a cell into the next.
        const QUARTER: f64 = TERRAIN_CELL_UNITS / rt3_kit::quarters::QUARTERS as f64;
        let mut parts = vec![0.0, 1.0];
        for axis in 0..2 {
            let (low, high) = (from[axis].min(to[axis]), from[axis].max(to[axis]));
            let first = (low / QUARTER).ceil() as i64;
            let lines = (first..).map(|line| line as f64 * QUARTER);
            let crossed = lines.take_while(|line| *line < high);
            parts.extend(crossed.map(|line| (line - from[axis]) / (to[axis] - from[axis])));
        }
        parts.sort_by(f64::total_cmp);
        let on = |part: f64| [0, 1].map(|axis| from[axis] + (to[axis] - from[axis]) * part);
        // Between two such places it stays in one.
        let within = parts.windows(2).map(|pair| (pair[0] + pair[1]) / 2.0);
        let mut places = within.chain([0.0, 1.0]);
        places.any(|part| world.building_at(on(part)).is_some())
    })
}

/// The building of those a game drew that has ground under a rectangle.
pub(crate) fn building_under(
    corners: &[WorldPoint],
    world: &dyn TrackWorld,
) -> Option<(usize, String)> {
    let [a, b, _, d] = corners else { return None };
    const STEP: f64 = 11.5;
    let [across, down] = [b, d].map(|to| (distance(*a, *to) / STEP).ceil().max(1.0) as usize);
    let mut all = (0..=across).flat_map(|i| (0..=down).map(move |j| (i, j)));
    all.find_map(|(i, j)| {
        let (u, w) = (i as f64 / across as f64, j as f64 / down as f64);
        let at = [0, 1].map(|k| a[k] + (b[k] - a[k]) * u + (d[k] - a[k]) * w);
        world.building_at(at).map(named)
    })
}

/// The other company whose track something with these corners lies across, by its
/// stretches.
pub(crate) fn crossed_owner(
    world: &dyn TrackWorld,
    corners: &[WorldPoint],
    across: impl Fn(WorldPoint, WorldPoint) -> bool,
) -> Option<String> {
    let crossed = |one: &&Railway| {
        let near = one.lines.iter();
        let near = near.filter(|line| !line.is_far_from(corners, 0.0));
        let mut legs = near.flat_map(StandingLine::surface);
        legs.any(|[a, b]| across(a, b))
    };
    world
        .others()
        .iter()
        .find(crossed)
        .map(|one| one.name.clone())
}

/// A point a path end can snap to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapTarget {
    pub at: WorldPoint,
    pub kind: TargetKind,
}

/// What track validation needs to know about the world. A session provides
/// it ([`SessionTrackWorld`]); a client host drafting paths passes the same.
pub trait TrackWorld {
    /// Whose sines and angles the game goes by.
    fn angles(&self) -> Angles {
        Angles::Rounded
    }
    /// Chain ends, interior pieces and the connection points of unattached
    /// stations, as of the session's current state.
    fn targets(&self) -> Vec<SnapTarget>;
    /// Whether a point lies on the decoded terrain grid.
    fn inside_map(&self, at: WorldPoint) -> bool;
    /// Whether a point is water by the declared point rule.
    fn is_water(&self, at: WorldPoint) -> bool;
    /// Whether the map's own table has water there, at whatever height: only track that is
    /// laid so ([`Laying::rivers`]) takes that for water.
    fn is_river(&self, _at: WorldPoint) -> bool {
        false
    }
    /// The map's own table of water, in a game where all track and every station go by it.
    fn water_table(&self) -> Option<&Rivers> {
        None
    }
    /// The terrain height at a point on the map.
    fn height(&self, at: WorldPoint) -> f64;
    /// The building footprints to keep track out of.
    fn footprints(&self) -> Vec<Footprint>;
    /// The declared straight legs between consecutive saved pieces of a
    /// chain, as pairs of their targets. A point on a leg is an interior
    /// contact on its nearer piece (`Network::snap_candidates`), for the
    /// client core's snap and the session's orders alike. Empty by default.
    fn saved_legs(&self) -> Vec<[SnapTarget; 2]> {
        Vec::new()
    }
    /// The year, where track that crosses water is a bridge
    /// ([`crate::bridge`]); `None` where it lies on the water, as it did
    /// before there were bridges.
    fn bridge_year(&self) -> Option<u32> {
        None
    }
    /// Whether water is open water, not a river: only that takes a suspension
    /// bridge. All water is, where a world does not know.
    fn is_open_water(&self, _at: WorldPoint) -> bool {
        true
    }
    /// The company's cash and the prices; `None` where building is free.
    fn funds(&self) -> Option<Funds> {
        None
    }
    /// What the original's prices of track are multiplied by
    /// ([`crate::pieces`]); `None` where track has one price a unit.
    fn piece_factors(&self) -> Option<Factors> {
        None
    }
    /// How many trees stand on the cell of a place, for those prices.
    fn trees(&self, _at: WorldPoint) -> u8 {
        0
    }
    /// The rights the company lacks to build at a place ([`crate::territory`]);
    /// `None` where it may, and everywhere in a game without territories.
    fn no_rights(&self, _at: WorldPoint) -> Option<NoRights> {
        None
    }
    /// Whether the company lacks the rights in some territory of the map.
    fn has_borders(&self) -> bool {
        false
    }
    /// The railways of other companies that stand on the map ([`crate::standing`]).
    fn others(&self) -> &[Railway] {
        &[]
    }
    /// Whether track may join that of those companies ([`shared`]).
    fn shares_track(&self) -> bool {
        false
    }
    /// How a path is laid in this world ([`crate::laying`]).
    fn laying(&self) -> Laying {
        Laying::default()
    }
    /// Where a path would cross track that is there.
    fn crossings(&self, _points: &[WorldPoint]) -> Vec<Crossing> {
        Vec::new()
    }
    /// The tunnels and overpasses of a path laid so, and its bridges over dry valleys.
    fn decks(&self, _points: &[WorldPoint]) -> Vec<Deck> {
        Vec::new()
    }
    /// Those of them that go over dry valleys.
    fn valleys(&self, _points: &[WorldPoint]) -> Vec<Deck> {
        Vec::new()
    }
    /// The building that a game drew on whose ground a place lies, by its place in the list,
    /// and what it is.
    fn building_at(&self, _at: WorldPoint) -> Option<(usize, &str)> {
        None
    }
    /// Whether a game's own buildings are in the way at all.
    fn has_obstacles(&self) -> bool {
        false
    }
    /// The steepest ground plain track may lie on, over the length of a piece; `None` where
    /// it lies on any.
    fn steepest(&self) -> Option<f64> {
        None
    }
    /// What the scenario keeps the company from building now: track apart from its own only
    /// once it owns some.
    fn build_bars(&self) -> BuildBars {
        BuildBars::default()
    }
    /// How many pieces of track the company may still lay, a double one twice; `None` where
    /// the scenario does not limit it.
    fn track_left(&self) -> Option<usize> {
        None
    }
}

/// How an end of a committed path joins the existing network.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Join {
    /// The end of chain `chain` at `piece`.
    ChainEnd { piece: usize, chain: usize },
    /// Connection point `point` of station `station`.
    Station { station: usize, point: u8 },
    /// End `end` (0 start, 1 end) of path `path`, the `path`-th path
    /// committed to the network; the next path starts from the last one's
    /// end.
    CommittedEnd { path: usize, end: u8 },
    /// A point of the line of path `path` that is not a free end: the new
    /// track branches off there (#360). The point is the new path's own.
    Branch { path: usize },
    /// A point of the line of another company, by its number, in a game where companies may
    /// join each other's track ([`shared`]). It names no path of theirs: those get other
    /// numbers as the company builds. The point is the new path's own.
    Another { company: u32 },
}

/// The order draft for one committed polyline (design section 4: the
/// declared world-space path order).
#[derive(Debug, Clone, PartialEq)]
pub struct BuildTrackPath {
    /// The vertices, start first, in world units.
    pub points: Vec<WorldPoint>,
    /// How the start and the end join the network; `None` is a free end.
    pub joins: [Option<Join>; 2],
}

/// A named reason a draft is refused (design section 4, validation table).
#[derive(Debug, Clone, PartialEq)]
pub enum Refusal {
    OutsideMap {
        point: usize,
    },
    InWater {
        point: usize,
    },
    CrossesFootprint {
        slot: usize,
        building_type: String,
        provenance: Provenance,
        segment: usize,
    },
    TooSharp {
        vertex: usize,
        degrees: f64,
    },
    /// The ground rises or falls more along one piece at `at` than plain track may lie on:
    /// `grade` is that over the piece's length.
    TooSteep {
        at: WorldPoint,
        grade: f64,
    },
    TooShort {
        length: f64,
    },
    TooLong {
        length: f64,
    },
    SelfOverlap {
        segments: [usize; 2],
    },
    Unconnected,
    JunctionUnsupported {
        contact: Contact,
    },
    LoopUnsupported,
    /// A branch or a loop would lie on track that is there for `length`
    /// units, more than [`MOST_ON_TRACK`].
    OverTrack {
        length: f64,
    },
    /// The path crosses `length` units of open water, and the year is before
    /// the first bridge that may.
    OpenWater {
        length: f64,
        year: u32,
    },
    /// The path has a bridge of a kind that comes only in a later year.
    BridgeNotYet {
        since: u32,
    },
    /// Electric track comes only in a later year.
    WireNotYet {
        since: u32,
    },
    /// The scenario lets nobody lay track.
    Barred,
    /// The scenario lets the company lay fewer pieces than the path takes.
    NoTrackLeft {
        needed: usize,
        left: usize,
    },
    /// An order's join at end `end` (0 start, 1 end) is not one the network
    /// offers now, or the path's end point is not at it. The client core
    /// never drafts one; a log can hold one.
    JoinMismatch {
        end: u8,
    },
    /// The path ends on another company's track, or lies along it for `length` units.
    OthersTrack {
        owner: String,
        length: f64,
    },
    /// The company has no rights in a territory the path runs through.
    NoRights(NoRights),
    /// The company cannot pay for the path. Only in a game with costs.
    TooExpensive(Shortfall),
}

impl Refusal {
    /// The reason's name, as the message area shows it.
    pub fn name(&self) -> &'static str {
        match self {
            Refusal::OutsideMap { .. } => "OutsideMap",
            Refusal::InWater { .. } => "InWater",
            Refusal::CrossesFootprint { .. } => "CrossesFootprint",
            Refusal::TooSharp { .. } => "TooSharp",
            Refusal::TooSteep { .. } => "TooSteep",
            Refusal::TooShort { .. } => "TooShort",
            Refusal::TooLong { .. } => "TooLong",
            Refusal::SelfOverlap { .. } => "SelfOverlap",
            Refusal::Unconnected => "Unconnected",
            Refusal::JunctionUnsupported { .. } => "JunctionUnsupported",
            Refusal::LoopUnsupported => "LoopUnsupported",
            Refusal::OverTrack { .. } => "OverTrack",
            Refusal::OpenWater { .. } => "OpenWater",
            Refusal::BridgeNotYet { .. } => "BridgeNotYet",
            Refusal::WireNotYet { .. } => "WireNotYet",
            Refusal::NoTrackLeft { .. } => "NoTrackLeft",
            Refusal::Barred => "TrackBarred",
            Refusal::OthersTrack { .. } => "OthersTrack",
            Refusal::NoRights(_) => "NoRights",
            Refusal::JoinMismatch { .. } => "JoinMismatch",
            Refusal::TooExpensive(_) => "TooExpensive",
        }
    }
}

/// A point on the network that is not an end: joining there would make a
/// junction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Contact {
    /// A world piece inside a chain, or a world chain end a committed path
    /// extended.
    Piece { piece: usize, chain: usize },
    /// An end of a committed path that is no longer a chain end: a later
    /// path continued from it.
    Committed { path: usize, end: u8 },
    /// A point between the ends of a committed path, on `segment`.
    Path { path: usize, segment: usize },
}

/// How a draft end touches the network: a join, an interior contact, or
/// free.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Free,
    Join(Join),
    Interior(Contact),
}

/// The grade colour band of a segment (colour is never the only channel:
/// the percentage is shown too).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GradeBand {
    Green,
    Yellow,
    Red,
}

/// The band for a grade (rise over run, unsigned).
pub fn grade_band(grade: f64) -> GradeBand {
    if grade > RED_GRADE {
        GradeBand::Red
    } else if grade > EASY_GRADE {
        GradeBand::Yellow
    } else {
        GradeBand::Green
    }
}

/// A point a click could snap to, and the end it would make.
pub type Candidate = (WorldPoint, End);

/// The track network's topology as committed paths changed it: which chains
/// are joined, which ends are still free, which stations are attached. The
/// client core keeps one for its drafts; the session keeps the authoritative
/// one.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Network {
    /// Stations a commit attached.
    attached: Vec<usize>,
    /// World chain ends a commit extended: interior now.
    extended: Vec<usize>,
    /// Ends of committed paths that are still chain ends: point, path, end.
    live_ends: Vec<(WorldPoint, usize, u8)>,
    /// Ends of committed paths a later path continued from: interior now.
    consumed_ends: Vec<(WorldPoint, usize, u8)>,
    /// The points of each committed path, by commit index.
    paths: Vec<Vec<WorldPoint>>,
    /// The joins of each committed path, by commit index.
    joins: Vec<[Option<Join>; 2]>,
    /// How each of them is laid, by commit index.
    laid: Vec<Laid>,
    /// The paths that are a station's own track, with the station's id.
    station_tracks: Vec<(usize, usize)>,
    /// The stations that stand on track that was there, in build order.
    stands: Vec<Stand>,
    commits: usize,
    /// Everything built, oldest first: what an undo builds again without the
    /// last.
    builds: Vec<Build>,
    /// What no undo takes away: the railway that stood on the map as the game began, whose
    /// lines are the first paths, and all that was there when something was taken down last.
    stood: Option<Arc<Stood>>,
}

/// The lines of a railway that stood as the game began, as far as they still do, and the
/// network that no undo takes away.
#[derive(Debug, PartialEq)]
struct Stood {
    lines: Arc<Vec<StandingLine>>,
    alone: Network,
}

/// One thing built on the network.
#[derive(Debug, Clone, PartialEq)]
enum Build {
    Path(BuildTrackPath, Laid),
    /// A second track beside pieces that were there.
    Second(Vec<(usize, Second)>),
    /// A wire over pieces that were there.
    Wire(Vec<(usize, Second)>),
    /// A station with its own track.
    Station {
        station: usize,
        at: WorldPoint,
        heading: f64,
        angles: Angles,
    },
    /// A station on track that was there.
    Stand {
        station: usize,
        path: usize,
        at: WorldPoint,
    },
    /// A tower or a shed on track that was there, by its place among the company's
    /// buildings.
    Service {
        building: usize,
        path: usize,
        at: WorldPoint,
    },
}

/// A station on a path that was there before it.
#[derive(Debug, Clone, PartialEq)]
struct Stand {
    station: usize,
    path: usize,
    /// Where trains stop: a point of the path.
    at: WorldPoint,
}

/// A place on a path where a station can stand.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackSpot {
    pub path: usize,
    /// The point of the path's line, where trains would stop.
    pub at: WorldPoint,
    /// The unit direction the path runs there, from its start to its end.
    pub along: WorldPoint,
}

/// Declared: a station on track stands at least this far from either end of
/// the path, so that its building does not reach past it.
pub const STAND_FROM_END: f64 = 40.0;

/// Where the building of a station on track at `spot` stands: its centre and
/// its heading. Its track side faces the line, as a trackside station's does;
/// `flipped` puts it on the other side.
pub fn station_on_track(spot: &TrackSpot, flipped: bool) -> (WorldPoint, f64) {
    station_on_track_by(Angles::Rounded, spot, flipped)
}

pub(crate) fn station_on_track_by(
    angles: Angles,
    spot: &TrackSpot,
    flipped: bool,
) -> (WorldPoint, f64) {
    let way = if flipped { -1.0 } else { 1.0 };
    let [x, z] = spot.along.map(|part| part * way);
    let heading = angles.atan2(-z, x);
    let (sin, cos) = angles.sin_cos(heading);
    let at = [
        spot.at[0] - STATION_TRACK_OFFSET * sin,
        spot.at[1] - STATION_TRACK_OFFSET * cos,
    ];
    (at, heading)
}

/// Checks a station on the track of path `path` at `at` (`BuildStationOnTrack`):
/// the point is on the line and clear of its ends, and the building meets the
/// rules of the other stations. Returns the building's centre and heading.
pub fn check_station_on_track(
    world: &dyn TrackWorld,
    network: &Network,
    path: usize,
    at: WorldPoint,
    flipped: bool,
) -> Result<(WorldPoint, f64), StationRefusal> {
    allows_stations(world)?;
    // Of a line that stood on the map the places off the ground are left out of those a
    // station is offered.
    let on_line = |points: &Vec<WorldPoint>| nearest_segment(points, at).1 <= CONTACT_TOLERANCE;
    if network.standing_line(path).is_some()
        && network.paths().get(path).is_some_and(on_line)
        && network.is_raised(path, at, world)
    {
        return Err(StationRefusal::TrackRaised);
    }
    let spot = network
        .spot_on(path, at)
        .filter(|spot| distance(spot.at, at) <= CONTACT_TOLERANCE)
        .ok_or(StationRefusal::NotOnTrack)?;
    if network.is_raised(path, at, world) {
        return Err(StationRefusal::TrackRaised);
    }
    // The point as the order names it, whatever finding it again made of it.
    let (centre, heading) = station_on_track_by(world.angles(), &TrackSpot { at, ..spot }, flipped);
    check_site(world, centre, heading, &[at], &[])?;
    let polygon = station_polygon_by(world.angles(), centre, heading);
    let across = |a: WorldPoint, b: WorldPoint| segment_crosses_polygon(a, b, &polygon);
    if let Some(path) = network.crossed_on_the_surface(across) {
        return Err(StationRefusal::OverlapsTrack { path });
    }
    pay_station(world)?;
    Ok((centre, heading))
}

impl Network {
    /// The network of a railway that stands as a game begins: a path for each line, and
    /// the stations that stand on them, each with its line and its place there. Its lines
    /// join where they meet, and the player's track can join their free ends and branch
    /// off them. It is among no builds, so no undo reaches it.
    pub fn standing(lines: Vec<StandingLine>, stations: &[(usize, usize, WorldPoint)]) -> Network {
        let mut alone = Network {
            commits: lines.len(),
            ..Network::default()
        };
        for (path, line) in lines.iter().enumerate() {
            let points = line.points().to_vec();
            let last = points[points.len() - 1];
            let closed = points[0] == last;
            for (end, at) in [points[0], last].into_iter().enumerate() {
                if line.onto[end].is_none() && !closed {
                    alone.live_ends.push((at, path, end as u8));
                }
            }
            let join = |onto: Option<usize>| onto.map(|path| Join::Branch { path });
            alone.joins.push(line.onto.map(join));
            alone.paths.push(points);
            alone.laid.push(Laid::default());
        }
        for &(station, path, at) in stations {
            alone.give_point(path, at);
            alone.stands.push(Stand { station, path, at });
        }
        let mut network = alone.clone();
        network.stood = Some(Arc::new(Stood {
            lines: Arc::new(lines),
            alone,
        }));
        network
    }

    /// The network before anything was built that an undo could take back.
    fn as_it_stood(&self) -> Network {
        match &self.stood {
            Some(stood) => Network {
                stood: Some(Arc::clone(stood)),
                ..stood.alone.clone()
            },
            None => Network::default(),
        }
    }

    /// The lines that stood as the game began: the first paths.
    pub fn standing_lines(&self) -> Option<&Arc<Vec<StandingLine>>> {
        self.stood.as_ref().map(|stood| &stood.lines)
    }

    /// The line a path is, if it stood as the game began.
    pub fn standing_line(&self, path: usize) -> Option<&StandingLine> {
        self.standing_lines()?.get(path)
    }

    /// Whether anything was built that an undo could take back.
    pub fn has_builds(&self) -> bool {
        !self.builds.is_empty()
    }

    /// What lies between each two points of a path that stood as the game began. A
    /// station or a branch may have given it more points than it had.
    pub fn standing_pieces(&self, path: usize) -> Option<Vec<Piece>> {
        let line = self.standing_line(path)?;
        let ends = crate::bridge::vertex_distances(&self.paths[path]);
        let middles = ends.windows(2).map(|pair| (pair[0] + pair[1]) / 2.0);
        Some(middles.map(|along| *line.piece_at(along)).collect())
    }

    /// Whether the track of a path is off the ground at `at`, a point of its line: on a
    /// bridge, on a ramp or in a tunnel.
    pub fn is_raised(&self, path: usize, at: WorldPoint, world: &dyn TrackWorld) -> bool {
        match self.standing_line(path) {
            Some(line) => !line.is_on_ground(self.along(path, at)),
            None => crate::bridge::is_raised(&self.paths[path], at, &self.as_built(path, world)),
        }
    }

    /// The stretches of a path off the ground, in its order.
    pub fn raised(&self, path: usize, world: &dyn TrackWorld) -> Vec<crate::bridge::Raised> {
        match self.standing_line(path) {
            Some(line) => line.raised(),
            None => crate::bridge::raised(&self.paths[path], &self.as_built(path, world)),
        }
    }

    /// The first path that something lies across, by its stretches. One over a tunnel
    /// does not.
    pub(crate) fn crossed_on_the_surface(
        &self,
        across: impl Fn(WorldPoint, WorldPoint) -> bool,
    ) -> Option<usize> {
        let mut paths = 0..self.paths.len();
        paths.find(|path| match self.standing_line(*path) {
            Some(line) => line.surface().any(|[a, b]| across(a, b)),
            None => {
                let mut legs = self.legs_on_the_surface(*path).into_iter();
                legs.any(|[a, b]| across(a, b))
            }
        })
    }

    /// How far along a path the point of its line nearest to `at` is.
    fn along(&self, path: usize, at: WorldPoint) -> f64 {
        let points = &self.paths[path];
        let (segment, _) = nearest_segment(points, at);
        let on = nearest_on_segment(at, points[segment], points[segment + 1]);
        path_length(&points[..=segment]) + distance(points[segment], on)
    }

    /// Which segments of a path lie on the ground, for one that stood as the game began;
    /// `None` where every one may do.
    pub(crate) fn on_the_ground(&self, path: usize) -> Option<Vec<bool>> {
        let pieces = self.standing_pieces(path)?;
        let ground = |piece: &Piece| piece.carrier == Carrier::Ground;
        Some(pieces.iter().map(ground).collect())
    }

    /// The network without the last thing built, equal to the network before
    /// it: everything else is recorded again in order. `None` without a
    /// build.
    pub fn without_last(&self) -> Option<Network> {
        let (_, kept) = self.builds.split_last()?;
        let mut network = self.as_it_stood();
        for build in kept {
            match build {
                Build::Path(path, laid) => network.record_laid(path, laid.clone()),
                Build::Second(pieces) => network.record_second(pieces.clone()),
                Build::Wire(pieces) => network.record_wire(pieces.clone()),
                Build::Station {
                    station,
                    at,
                    heading,
                    angles,
                } => network.record_station_by(*angles, *station, *at, *heading),
                Build::Stand { station, path, at } => network.record_stand(*station, *path, *at),
                Build::Service { building, path, at } => {
                    network.record_service(*building, *path, *at);
                }
            }
        }
        Some(network)
    }

    /// The station that is the last thing built, on track or with its own.
    pub fn last_station(&self) -> Option<usize> {
        match self.builds.last()? {
            Build::Path(..) | Build::Second(_) | Build::Wire(_) | Build::Service { .. } => None,
            Build::Station { station, .. } | Build::Stand { station, .. } => Some(*station),
        }
    }

    /// The tower or the shed that is the last thing built, by its place among the
    /// company's buildings.
    pub fn last_service(&self) -> Option<usize> {
        match self.builds.last()? {
            Build::Service { building, .. } => Some(*building),
            _ => None,
        }
    }

    /// Where a line branches off another.
    pub fn junctions(&self) -> Vec<WorldPoint> {
        let ends = self.joins.iter().zip(&self.paths);
        let ends = ends.flat_map(|(joins, points)| {
            let at = [points.first(), points.last()];
            joins.iter().zip(at).filter_map(|(join, at)| match join {
                Some(Join::Branch { .. }) => at.copied(),
                _ => None,
            })
        });
        ends.collect()
    }

    /// The first path other than `path`, and than those that go on from its ends, that
    /// something beside it lies across.
    pub(crate) fn crossed_beside(
        &self,
        path: usize,
        across: impl Fn(WorldPoint, WorldPoint) -> bool,
    ) -> Option<usize> {
        let ends = |path: usize| [self.paths[path].first(), self.paths[path].last()];
        let goes_on = |other: usize| {
            let own = ends(path);
            ends(other).iter().any(|end| own.contains(end))
        };
        let mut others = (0..self.paths.len()).filter(|other| !goes_on(*other));
        others.find(|other| match self.standing_line(*other) {
            Some(line) => line.surface().any(|[a, b]| across(a, b)),
            None => {
                let mut legs = self.legs_on_the_surface(*other).into_iter();
                legs.any(|[a, b]| across(a, b))
            }
        })
    }

    /// The path a station on track stands on, and the point there trains stop
    /// at, by its place among the path's points.
    pub fn stand_of(&self, station: usize) -> Option<(usize, usize)> {
        let stand = self.stands.iter().find(|stand| stand.station == station)?;
        let vertex = self.paths[stand.path]
            .iter()
            .position(|point| *point == stand.at)?;
        Some((stand.path, vertex))
    }

    /// Records a station that stands at `at`, a point of the line of `path`.
    pub fn record_stand(&mut self, station: usize, path: usize, at: WorldPoint) {
        self.give_point(path, at);
        self.stands.push(Stand { station, path, at });
        self.builds.push(Build::Stand { station, path, at });
    }

    /// Records a tower or a shed at `at`, a point of the line of `path`.
    pub fn record_service(&mut self, building: usize, path: usize, at: WorldPoint) {
        self.give_point(path, at);
        self.builds.push(Build::Service { building, path, at });
    }

    /// Gives path `path` the point `at` of its line, if it has none there, so
    /// the line stays as it was.
    fn give_point(&mut self, path: usize, at: WorldPoint) {
        let points = &mut self.paths[path];
        if !points.contains(&at) {
            let (segment, _) = nearest_segment(points, at);
            points.insert(segment + 1, at);
        }
    }

    /// The branch that track touching the line at `at` makes there, and the
    /// point it starts from: a little off a point of the line is that point,
    /// and beside a station it leaves the line at the end of the station's
    /// own track. `None` where track that came with the save is touched.
    pub fn branch_at(&self, contact: Contact, at: WorldPoint) -> Option<(WorldPoint, Join)> {
        let (path, at) = match contact {
            Contact::Piece { .. } => return None,
            Contact::Committed { path, end } => {
                let points = &self.paths[path];
                (path, points[if end == 0 { 0 } else { points.len() - 1 }])
            }
            Contact::Path { path, .. } => {
                let points = &self.paths[path];
                let near = |point: &&WorldPoint| distance(**point, at) < 1.0;
                (path, points.iter().find(near).copied().unwrap_or(at))
            }
        };
        if self.station_of(path).is_none() {
            return self
                .is_branch_point(path, at)
                .then_some((at, Join::Branch { path }));
        }
        // The station's track stays clear: the track that goes on from its
        // nearer end branches.
        let own = &self.paths[path];
        let end = [own[0], own[own.len() - 1]]
            .into_iter()
            .min_by(|a, b| distance(*a, at).total_cmp(&distance(*b, at)))?;
        (0..self.paths.len())
            .find(|other| *other != path && self.is_branch_point(*other, end))
            .map(|other| (end, Join::Branch { path: other }))
    }

    /// The branch nearest to `near` off any of `paths`. `None` where that is
    /// a free end, which track goes on from instead.
    pub fn branch_nearest(
        &self,
        paths: impl Iterator<Item = usize>,
        near: WorldPoint,
    ) -> Option<(WorldPoint, Join)> {
        let (at, path, segment) = paths
            .filter_map(|path| {
                let points = &self.paths[path];
                let segment = match self.on_the_ground(path) {
                    None => nearest_segment(points, near).0,
                    Some(ground) => {
                        let far = |segment: &usize| {
                            let (a, b) = (points[*segment], points[segment + 1]);
                            distance(near, nearest_on_segment(near, a, b))
                        };
                        let able = (0..ground.len()).filter(|segment| ground[*segment]);
                        able.min_by(|a, b| far(a).total_cmp(&far(b)))?
                    }
                };
                let at = nearest_on_segment(near, points[segment], points[segment + 1]);
                Some((at, path, segment))
            })
            .min_by(|a, b| distance(a.0, near).total_cmp(&distance(b.0, near)))?;
        self.branch_at(Contact::Path { path, segment }, at)
    }

    /// Whether track can branch off path `path` at exactly `at`: on its line,
    /// not at a free end, and not on a station's own track.
    fn is_branch_point(&self, path: usize, at: WorldPoint) -> bool {
        let Some(points) = self.paths.get(path) else {
            return false;
        };
        let live = |end: &(WorldPoint, usize, u8)| end.0 == at;
        self.station_of(path).is_none()
            && !self.live_ends.iter().any(live)
            && (points.contains(&at)
                || (nearest_segment(points, at).1 <= CONTACT_TOLERANCE
                    && points.iter().all(|point| distance(*point, at) > 1e-3)))
    }

    /// The two unit directions in which a branch can leave path `path` at
    /// `at`, a point of its line: along the line, either way.
    pub fn branch_ways(&self, path: usize, at: WorldPoint) -> [WorldPoint; 2] {
        let points = &self.paths[path];
        let toward = |to: WorldPoint| {
            let length = distance(at, to);
            [(to[0] - at[0]) / length, (to[1] - at[1]) / length]
        };
        let back = |way: WorldPoint| [-way[0], -way[1]];
        let last = points.len() - 1;
        match points.iter().position(|point| *point == at) {
            Some(0) => {
                let way = toward(points[1]);
                [way, back(way)]
            }
            Some(vertex) if vertex == last => {
                let way = back(toward(points[last - 1]));
                [way, back(way)]
            }
            Some(vertex) => [toward(points[vertex + 1]), toward(points[vertex - 1])],
            None => {
                let (segment, _) = nearest_segment(points, at);
                [toward(points[segment + 1]), toward(points[segment])]
            }
        }
    }

    /// The place on path `path` nearest to `near` where a station can stand:
    /// not nearer than [`STAND_FROM_END`] to its ends. `None` for a path
    /// too short for one, and for a station's own track.
    pub fn spot_on(&self, path: usize, near: WorldPoint) -> Option<TrackSpot> {
        let points = self.paths.get(path)?;
        let length = path_length(points);
        if self.station_of(path).is_some() || length < 2.0 * STAND_FROM_END {
            return None;
        }
        let ground = self.on_the_ground(path);
        let mut walked = 0.0;
        let mut nearest: Option<(f64, TrackSpot)> = None;
        for (segment, pair) in points.windows(2).enumerate() {
            let (a, b) = (pair[0], pair[1]);
            let span = distance(a, b);
            // What of this segment is clear of the path's ends.
            let low = (STAND_FROM_END - walked).max(0.0);
            let high = (length - STAND_FROM_END - walked).min(span);
            walked += span;
            let raised = ground.as_ref().is_some_and(|ground| !ground[segment]);
            if span == 0.0 || low > high || raised {
                continue;
            }
            let along = [(b[0] - a[0]) / span, (b[1] - a[1]) / span];
            let on = |part: f64| [a[0] + along[0] * part, a[1] + along[1] * part];
            let part = (near[0] - a[0]) * along[0] + (near[1] - a[1]) * along[1];
            // A point a little off a vertex is that vertex.
            let at = match part.clamp(low, high) {
                part if part < 1.0 && low == 0.0 => a,
                part if span - part < 1.0 && high == span => b,
                part => on(part),
            };
            let away = distance(at, near);
            if nearest.is_none_or(|(least, _)| away < least) {
                nearest = Some((away, TrackSpot { path, at, along }));
            }
        }
        nearest.map(|(_, spot)| spot)
    }

    /// The place on any path nearest to `near` where a station can stand.
    pub fn spot_near(&self, near: WorldPoint) -> Option<TrackSpot> {
        (0..self.paths.len())
            .filter_map(|path| self.spot_on(path, near))
            .min_by(|a, b| distance(a.at, near).total_cmp(&distance(b.at, near)))
    }

    /// Records the track a trackside station brings along: a path of its own
    /// with two free ends. It needs no join, unlike a path the player lays.
    pub fn record_station(&mut self, station: usize, at: WorldPoint, heading: f64) {
        self.record_station_by(Angles::Rounded, station, at, heading);
    }

    pub(crate) fn record_station_by(
        &mut self,
        angles: Angles,
        station: usize,
        at: WorldPoint,
        heading: f64,
    ) {
        self.station_tracks.push((self.commits, station));
        let track = BuildTrackPath {
            points: station_track_by(angles, at, heading).to_vec(),
            joins: [None, None],
        };
        self.add_path(&track, Laid::default());
        self.builds.push(Build::Station {
            station,
            at,
            heading,
            angles,
        });
    }

    /// The station whose own track path `path` is.
    pub fn station_of(&self, path: usize) -> Option<usize> {
        self.station_tracks
            .iter()
            .find(|(track, _)| *track == path)
            .map(|(_, station)| *station)
    }

    /// The path that is a trackside station's own track.
    pub fn track_of(&self, station: usize) -> Option<usize> {
        self.station_tracks
            .iter()
            .find(|(_, id)| *id == station)
            .map(|(track, _)| *track)
    }

    /// Whether other track continues path `path` at either end.
    pub fn is_continued(&self, path: usize) -> bool {
        self.consumed_ends.iter().any(|(_, p, _)| *p == path)
    }

    /// The ends of path `path` that are still free: the point, the join a
    /// path there names, and the unit direction that leads out of it.
    pub fn free_ends(&self, path: usize) -> Vec<(WorldPoint, Join, WorldPoint)> {
        self.live_ends
            .iter()
            .filter(|(_, p, _)| *p == path)
            .map(|(at, path, end)| {
                let join = Join::CommittedEnd {
                    path: *path,
                    end: *end,
                };
                (*at, join, self.outward(*path, *end))
            })
            .collect()
    }

    /// The free ends of every path, stations' own tracks among them.
    pub fn all_free_ends(&self) -> Vec<WorldPoint> {
        self.live_ends.iter().map(|(at, _, _)| *at).collect()
    }

    /// The unit directions in which track can lead out of `at`, where it
    /// touches the network as `end` says and the network knows them: one at
    /// the end of a path, two at a branch, none on free ground. None either
    /// where a path ends at a station without track of its own, which it may
    /// leave any way.
    pub fn ways_out(&self, end: End, at: WorldPoint) -> Vec<WorldPoint> {
        match end {
            End::Join(Join::Branch { path }) => self.branch_ways(path, at).to_vec(),
            _ => self.way_out(end).into_iter().collect(),
        }
    }

    fn way_out(&self, end: End) -> Option<WorldPoint> {
        match end {
            End::Join(Join::CommittedEnd { path, end }) => {
                let join = self.joins.get(path)?[usize::from(end)];
                (!matches!(join, Some(Join::Station { .. }))).then(|| self.outward(path, end))
            }
            _ => None,
        }
    }

    fn outward(&self, path: usize, end: u8) -> WorldPoint {
        let points = &self.paths[path];
        let last = points.len() - 1;
        let (at, inner) = if end == 0 {
            (points[0], points[1])
        } else {
            (points[last], points[last - 1])
        };
        let length = distance(at, inner);
        [(at[0] - inner[0]) / length, (at[1] - inner[1]) / length]
    }

    /// A path that joins a station's own track runs on from it: its first
    /// leg there turns at most [`MAX_TURN_DEGREES`]. A branch leaves the line
    /// it joins the same way, to either side. The rule holds for these
    /// alone, so that paths of older logs stay valid.
    pub fn check_leads(&self, points: &[WorldPoint], ends: [End; 2]) -> Result<(), Refusal> {
        let last = points.len() - 1;
        for (end, vertex, next) in [(ends[0], 0, 1), (ends[1], last, last.saturating_sub(1))] {
            let bound = match end {
                End::Join(Join::CommittedEnd { path, .. }) => self.station_of(path).is_some(),
                End::Join(Join::Branch { .. }) => true,
                _ => false,
            };
            if last == 0 || !bound {
                continue;
            }
            let at = points[vertex];
            let degrees = self
                .ways_out(end, at)
                .into_iter()
                .map(|out| turn_degrees([at[0] - out[0], at[1] - out[1]], at, points[next]))
                .fold(f64::INFINITY, f64::min);
            if degrees > MAX_TURN_DEGREES + 1e-6 {
                return Err(Refusal::TooSharp { vertex, degrees });
            }
        }
        Ok(())
    }

    /// How many paths have been committed.
    pub fn commits(&self) -> usize {
        self.commits
    }

    /// The joins of each committed path, by commit index.
    pub fn joins(&self) -> &[[Option<Join>; 2]] {
        &self.joins
    }

    /// The points of each committed path, oldest first.
    pub fn paths(&self) -> &[Vec<WorldPoint>] {
        &self.paths
    }

    /// The points a click at `at` could snap to: legal ends (joins), then
    /// interior contacts (which only a refusal names). Each is listed with
    /// its position; a committed path contributes its nearest point to `at`.
    pub fn snap_candidates(
        &self,
        at: WorldPoint,
        world: &dyn TrackWorld,
    ) -> (Vec<Candidate>, Vec<Candidate>) {
        let mut legal: Vec<(WorldPoint, End)> = Vec::new();
        let mut interior: Vec<(WorldPoint, End)> = Vec::new();
        for target in world.targets() {
            match target.kind {
                TargetKind::ChainEnd { piece, chain } if self.extended.contains(&piece) => {
                    interior.push((target.at, End::Interior(Contact::Piece { piece, chain })))
                }
                TargetKind::ChainEnd { piece, chain } => {
                    legal.push((target.at, End::Join(Join::ChainEnd { piece, chain })))
                }
                TargetKind::InteriorPiece { piece, chain } => {
                    interior.push((target.at, End::Interior(Contact::Piece { piece, chain })))
                }
                TargetKind::StationPoint { station, .. } if self.attached.contains(&station) => {}
                TargetKind::StationPoint { station, point } => {
                    legal.push((target.at, End::Join(Join::Station { station, point })))
                }
            }
        }
        for (point, path, end) in &self.live_ends {
            legal.push((
                *point,
                End::Join(Join::CommittedEnd {
                    path: *path,
                    end: *end,
                }),
            ));
        }
        for (point, path, end) in &self.consumed_ends {
            interior.push((
                *point,
                End::Interior(Contact::Committed {
                    path: *path,
                    end: *end,
                }),
            ));
        }
        // Every point along a committed path is a contact; its ends are
        // listed above and win at equal distance.
        for (path, points) in self.paths.iter().enumerate() {
            for (segment, pair) in points.windows(2).enumerate() {
                interior.push((
                    nearest_on_segment(at, pair[0], pair[1]),
                    End::Interior(Contact::Path { path, segment }),
                ));
            }
        }
        // Every point along a declared saved leg is a contact on the leg's
        // nearer piece (the first at equal distance); the pieces themselves
        // are listed above and win at equal distance.
        for [a, b] in world.saved_legs() {
            let nearer = if distance(at, a.at) <= distance(at, b.at) {
                a
            } else {
                b
            };
            let contact = match nearer.kind {
                TargetKind::ChainEnd { piece, chain }
                | TargetKind::InteriorPiece { piece, chain } => Contact::Piece { piece, chain },
                TargetKind::StationPoint { .. } => continue,
            };
            interior.push((nearest_on_segment(at, a.at, b.at), End::Interior(contact)));
        }
        (legal, interior)
    }

    /// Validates an order as the session applies it, with the ends the
    /// client core would have given it:
    /// - a join must name the target the client core snaps to at the path's
    ///   end: the first legal target in `snap_candidates` order exactly
    ///   there. At the start it may instead be the last path's live end
    ///   there, which the client core takes as the next start after a
    ///   commit. A join that names an interior contact at that point (an
    ///   extended chain end, a continued committed end, an interior piece)
    ///   is that contact. A branch must name a path whose line the point is
    ///   on, away from free ends and stations' own track. Any other join is
    ///   `JoinMismatch`;
    /// - a free end on a legal target is `JoinMismatch` (the client core
    ///   would have joined it), and a free end on existing track (an
    ///   interior contact, a committed path, or a declared leg of the saved
    ///   chain, whose contact is the nearer piece) is that interior
    ///   contact.
    ///
    /// The whole path is then validated as a draft with those ends, so the
    /// design's rule order holds: geometry first, then `Unconnected`, then
    /// `JunctionUnsupported`.
    pub fn check_order(
        &self,
        path: &BuildTrackPath,
        world: &dyn TrackWorld,
    ) -> Result<(), Refusal> {
        let (Some(&first), Some(&last)) = (path.points.first(), path.points.last()) else {
            return Err(Refusal::TooShort { length: 0.0 });
        };
        let mut ends = [End::Free; 2];
        for (index, (join, at)) in path.joins.iter().zip([first, last]).enumerate() {
            let mismatch = Refusal::JoinMismatch { end: index as u8 };
            let (legal, interior) = self.snap_candidates(at, world);
            let Some(join) = join else {
                // A free end: on a legal target it should have joined; on
                // existing track it is an interior contact.
                let near = |(target, _): &&Candidate| distance(*target, at) <= CONTACT_TOLERANCE;
                if legal.iter().any(|candidate| near(&candidate)) {
                    return Err(mismatch);
                }
                if let Some((_, end)) = interior
                    .iter()
                    .filter(near)
                    .min_by(|a, b| distance(a.0, at).total_cmp(&distance(b.0, at)))
                {
                    ends[index] = *end;
                }
                continue;
            };
            if let Join::Branch { path } = *join {
                if !self.is_branch_point(path, at) {
                    return Err(mismatch);
                }
                ends[index] = End::Join(*join);
                continue;
            }
            if let Join::Another { company } = *join {
                if !shared::is_joint(world, company, at) {
                    return Err(mismatch);
                }
                ends[index] = End::Join(*join);
                continue;
            }
            let snapped = legal.iter().find(|(target, _)| *target == at);
            let continuation = index == 0
                && self.commits > 0
                && *join
                    == (Join::CommittedEnd {
                        path: self.commits - 1,
                        end: 1,
                    })
                && legal
                    .iter()
                    .any(|(target, end)| *end == End::Join(*join) && *target == at);
            if snapped.is_some_and(|(_, end)| *end == End::Join(*join)) || continuation {
                ends[index] = End::Join(*join);
                continue;
            }
            if snapped.is_some() {
                // The point is a legal target, but the client core would
                // have joined the first one there, not this.
                return Err(mismatch);
            }
            let contact = match *join {
                Join::ChainEnd { piece, chain } => Contact::Piece { piece, chain },
                Join::CommittedEnd { path, end } => Contact::Committed { path, end },
                Join::Station { .. } | Join::Branch { .. } | Join::Another { .. } => {
                    return Err(mismatch)
                }
            };
            if !interior
                .iter()
                .any(|(target, end)| *end == End::Interior(contact) && *target == at)
            {
                return Err(mismatch);
            }
            ends[index] = End::Interior(contact);
        }
        self.validate(&path.points, ends, world)
    }

    /// Validates a whole draft. The first failing rule, in the design's
    /// table order, is the refusal.
    pub fn validate(
        &self,
        points: &[WorldPoint],
        ends: [End; 2],
        world: &dyn TrackWorld,
    ) -> Result<(), Refusal> {
        if world.build_bars().track {
            return Err(Refusal::Barred);
        }
        if points.len() < 2 {
            return Err(Refusal::TooShort { length: 0.0 });
        }
        let geometry = validate_geometry(points, world, true);
        let last = points.len() - 1;
        let over_water = matches!(geometry, Err(Refusal::InWater { point }) if point == last);
        if geometry.is_ok() || over_water {
            // A crossing that is too wide already is no better for reaching
            // the far bank.
            crate::bridge::check(points, world)?;
        }
        geometry?;
        self.check_others(points, ends, world)?;
        self.check_leads(points, ends)?;
        shared::check_leads(points, ends, world)?;
        let joined = |end: End| matches!(end, End::Join(_));
        // The first track of a railway has nothing to join.
        let first = self.paths.is_empty() && world.targets().is_empty();
        if !joined(ends[0]) && !joined(ends[1]) && !first {
            return Err(Refusal::Unconnected);
        }
        for (end, at) in ends.into_iter().zip([points[0], points[last]]) {
            if let End::Interior(contact) = end {
                return Err(Refusal::JunctionUnsupported { contact });
            }
            // A branch leaves the line on the ground, not from a ramp.
            if let End::Join(Join::Branch { path }) = end {
                if self.is_raised(path, at, world) {
                    let (segment, _) = nearest_segment(&self.paths[path], at);
                    let contact = Contact::Path { path, segment };
                    return Err(Refusal::JunctionUnsupported { contact });
                }
            }
        }
        if let [End::Join(Join::Station { station: a, .. }), End::Join(Join::Station { station: b, .. })] =
            ends
        {
            if a == b {
                return Err(Refusal::LoopUnsupported);
            }
        }
        let branches = |end: &End| matches!(end, End::Join(Join::Branch { .. }));
        if ends.iter().any(branches) || self.closes_loop(ends) {
            let length = self.length_on_track(points, world);
            if length > MOST_ON_TRACK {
                return Err(Refusal::OverTrack { length });
            }
        }
        let left = world.track_left();
        if let Some(left) = left {
            let laid = Laid::of(points, world);
            let needed = pieces_of(points) + laid.double_pieces(points);
            if needed > left {
                return Err(Refusal::NoTrackLeft { needed, left });
            }
        }
        if let Some(funds) = world.funds() {
            afford(crate::bridge::cost(points, &funds, world), funds.cash)
                .map_err(Refusal::TooExpensive)?;
        }
        Ok(())
    }

    /// Another company's track is not joined and not built over: a path may cross it, as it
    /// may cross the company's own, and neither end on it nor lie along it.
    fn check_others(
        &self,
        points: &[WorldPoint],
        ends: [End; 2],
        world: &dyn TrackWorld,
    ) -> Result<(), Refusal> {
        use crate::session::others_track;
        if world.others().is_empty() {
            return Ok(());
        }
        let last = points[points.len() - 1];
        for (end, at) in ends.into_iter().zip([points[0], last]) {
            if matches!(end, End::Join(_)) {
                continue;
            }
            if let Some(found) = others_track(world.others(), at, BESIDE_OTHERS) {
                let owner = found.owner.name.clone();
                return Err(Refusal::OthersTrack { owner, length: 0.0 });
            }
        }
        let mut along: Vec<(&str, f64)> = Vec::new();
        for pair in points.windows(2) {
            let [a, b] = [pair[0], pair[1]];
            let middle = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
            let on = [a, middle, b].map(|at| others_track(world.others(), at, 1.0));
            if let [Some(one), Some(_), Some(_)] = on {
                let name = one.owner.name.as_str();
                let length = distance(a, b);
                match along.iter_mut().find(|(owner, _)| *owner == name) {
                    Some((_, sum)) => *sum += length,
                    None => along.push((name, length)),
                }
            }
        }
        match along
            .into_iter()
            .find(|(_, length)| *length > MOST_ON_TRACK)
        {
            Some((owner, length)) => Err(Refusal::OthersTrack {
                owner: owner.to_string(),
                length,
            }),
            None => Ok(()),
        }
    }

    /// Whether a path with these ends joins two places that hang together
    /// already.
    fn closes_loop(&self, ends: [End; 2]) -> bool {
        let part = |join: Join| match join {
            Join::ChainEnd { .. } => Some(Part::Saved),
            Join::CommittedEnd { path, .. } | Join::Branch { path } => Some(Part::Path(path)),
            Join::Station { .. } | Join::Another { .. } => None,
        };
        let [End::Join(from), End::Join(to)] = ends else {
            return false;
        };
        let (Some(from), Some(to)) = (part(from), part(to)) else {
            return false;
        };
        let mut reached = vec![from];
        let mut next = 0;
        while let Some(&here) = reached.get(next) {
            next += 1;
            for (path, joins) in self.joins.iter().enumerate() {
                let own = Part::Path(path);
                for other in joins.iter().flatten().filter_map(|join| part(*join)) {
                    for (a, b) in [(own, other), (other, own)] {
                        if a == here && !reached.contains(&b) {
                            reached.push(b);
                        }
                    }
                }
            }
        }
        reached.contains(&to)
    }

    /// How much of a polyline lies along track that is there: its segments
    /// whose ends and middle are within a unit of it.
    fn length_on_track(&self, points: &[WorldPoint], world: &dyn TrackWorld) -> f64 {
        let built = self.paths.iter().flat_map(|line| line.windows(2));
        let legs: Vec<[WorldPoint; 2]> = built
            .map(|pair| [pair[0], pair[1]])
            .chain(world.saved_legs().iter().map(|leg| leg.map(|end| end.at)))
            .collect();
        let on = |at: WorldPoint| {
            let mut near = legs.iter().filter(|leg| !far_apart(&leg[..], &[at], 1.0));
            near.any(|[a, b]| distance(nearest_on_segment(at, *a, *b), at) <= 1.0)
        };
        points
            .windows(2)
            .filter(|pair| {
                let [a, b] = [pair[0], pair[1]];
                on(a) && on(b) && on([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0])
            })
            .map(|pair| distance(pair[0], pair[1]))
            .sum()
    }

    /// Records a committed path: its ends become free ends unless they join
    /// something, and a line it branches off gets the point of the branch.
    pub fn record(&mut self, path: &BuildTrackPath) {
        self.record_laid(path, Laid::default());
    }

    /// The same of one that is laid in a way of its own.
    pub fn record_laid(&mut self, path: &BuildTrackPath, laid: Laid) {
        self.add_path(path, laid.clone());
        self.builds.push(Build::Path(path.clone(), laid));
    }

    fn add_path(&mut self, path: &BuildTrackPath, laid: Laid) {
        let index = self.commits;
        self.commits += 1;
        self.paths.push(path.points.clone());
        self.joins.push(path.joins);
        self.laid.push(laid);
        let last = path.points.len() - 1;
        for (end, join) in path.joins.iter().enumerate() {
            let at = path.points[if end == 0 { 0 } else { last }];
            match join {
                Some(Join::ChainEnd { piece, .. }) => self.extended.push(*piece),
                Some(Join::Branch { path }) => self.give_point(*path, at),
                // The other company's line stays as it is.
                Some(Join::Another { .. }) => {}
                Some(Join::CommittedEnd { path, end }) => {
                    if let Some(found) = self
                        .live_ends
                        .iter()
                        .position(|(_, p, e)| (*p, *e) == (*path, *end))
                    {
                        let consumed = self.live_ends.remove(found);
                        self.consumed_ends.push(consumed);
                    }
                }
                // The station is attached; its point stays the chain's end.
                Some(Join::Station { station, .. }) => {
                    self.attached.push(*station);
                    self.live_ends.push((at, index, end as u8));
                }
                None => self.live_ends.push((at, index, end as u8)),
            }
        }
    }
}

/// A point of a [`Chain`]: a saved piece, or a vertex of a committed path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChainPoint {
    Saved { piece: usize },
    Built { path: usize, vertex: usize },
}

/// One connected part of the network. Without branches it is one polyline,
/// from one end to the other; with them it is several lines that share the
/// points where they meet. Where two parts join, the shared point appears
/// once: as the saved piece if one of the parts is the saved chain, otherwise
/// as the end of the part walked first. The other part's id for that point is
/// kept in `merged`, so every point of every part still has a position.
#[derive(Debug, Clone, PartialEq)]
pub struct Chain {
    pub points: Vec<(ChainPoint, WorldPoint)>,
    /// The ids a join merged into a point of `points`, with that point's
    /// index.
    pub merged: Vec<(ChainPoint, usize)>,
    /// The lines the points form. A chain without branches has one, through
    /// all points in order.
    pub lines: Vec<Line>,
}

/// A line of a [`Chain`]: parts joined end to end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// The indices of its points in the chain, in order. A line that comes
    /// back to its start names that point twice.
    pub points: Vec<usize>,
    /// The paths in it, in commit order.
    pub paths: Vec<usize>,
    /// Whether the saved chain is in it.
    pub saved: bool,
}

/// Declared: what turning round where the line does not end costs a train
/// when it chooses its way, in world units. It takes a way round that is not
/// longer than this instead.
pub const TURN_BACK_COST: f64 = 1_000.0;

/// A place in the search for a way: the leg that led there, and its cost.
#[derive(Clone, Copy, PartialEq)]
struct Reached {
    cost: f64,
    leg: usize,
}

impl Eq for Reached {}

impl Ord for Reached {
    fn cmp(&self, other: &Reached) -> std::cmp::Ordering {
        // A min-heap on the cost.
        other
            .cost
            .total_cmp(&self.cost)
            .then_with(|| other.leg.cmp(&self.leg))
    }
}

impl PartialOrd for Reached {
    fn partial_cmp(&self, other: &Reached) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

fn position(
    points: &[(ChainPoint, WorldPoint)],
    merged: &[(ChainPoint, usize)],
    point: ChainPoint,
) -> Option<usize> {
    points.iter().position(|(id, _)| *id == point).or_else(|| {
        merged
            .iter()
            .find(|(id, _)| *id == point)
            .map(|(_, index)| *index)
    })
}

impl Chain {
    /// The index of a point in the chain, under its own id or the id a join
    /// merged into it.
    pub fn position(&self, point: ChainPoint) -> Option<usize> {
        position(&self.points, &self.merged, point)
    }

    /// The points a train passes from point `from` to point `to`, both among
    /// them: the shortest way over the chain's lines, where turning round at
    /// a branch counts as [`TURN_BACK_COST`].
    pub fn way(&self, from: usize, to: usize) -> Option<Vec<usize>> {
        self.way_over(&self.roads(), from, to)
    }

    /// How far each point is from one of them over the chain's lines, whichever way they turn.
    pub(crate) fn away_from(&self, from: usize) -> Vec<f64> {
        let roads = self.roads();
        let mut away = vec![f64::INFINITY; self.points.len()];
        let mut next = std::collections::BinaryHeap::new();
        away[from] = 0.0;
        next.push((std::cmp::Reverse(0u64), from));
        while let Some((_, at)) = next.pop() {
            for leg in &roads.leaving[at] {
                let to = roads.legs[*leg][1];
                let far = away[at] + roads.lengths[*leg];
                if far < away[to] {
                    away[to] = far;
                    next.push((std::cmp::Reverse((far * 1_024.0) as u64), to));
                }
            }
        }
        away
    }

    /// The chain's stretches, for more than one [`Chain::way_over`].
    pub(crate) fn roads(&self) -> Roads {
        let legs: Vec<[usize; 2]> = self
            .lines
            .iter()
            .flat_map(|line| line.points.windows(2))
            .flat_map(|pair| [[pair[0], pair[1]], [pair[1], pair[0]]])
            .collect();
        let mut leaving: Vec<Vec<usize>> = vec![Vec::new(); self.points.len()];
        for (leg, [start, _]) in legs.iter().enumerate() {
            leaving[*start].push(leg);
        }
        let length = |[a, b]: &[usize; 2]| distance(self.points[*a].1, self.points[*b].1);
        let lengths = legs.iter().map(length).collect();
        Roads {
            legs,
            lengths,
            leaving,
        }
    }

    /// [`Chain::way`] over the chain's own [`Chain::roads`].
    pub(crate) fn way_over(&self, roads: &Roads, from: usize, to: usize) -> Option<Vec<usize>> {
        if let [line] = self.lines.as_slice() {
            // A plain line has one way between two points.
            if line.points.len() == self.points.len() {
                let mut way: Vec<usize> = (from.min(to)..=from.max(to)).collect();
                if from > to {
                    way.reverse();
                }
                return Some(way);
            }
        }
        if from == to {
            return Some(vec![from]);
        }
        let Roads {
            legs,
            lengths,
            leaving,
        } = roads;
        let at = |point: usize| self.points[point].1;
        let mut before: Vec<Option<usize>> = vec![None; legs.len()];
        let mut best = vec![f64::INFINITY; legs.len()];
        let mut open = std::collections::BinaryHeap::new();
        for &leg in leaving.get(from)? {
            best[leg] = lengths[leg];
            open.push(Reached {
                cost: best[leg],
                leg,
            });
        }
        while let Some(Reached { cost, leg }) = open.pop() {
            if cost > best[leg] {
                continue;
            }
            let [start, end] = legs[leg];
            if end == to {
                let mut way = vec![end];
                let mut last = Some(leg);
                while let Some(leg) = last {
                    way.push(legs[leg][0]);
                    last = before[leg];
                }
                way.reverse();
                return Some(way);
            }
            for &next in &leaving[end] {
                let beyond = legs[next][1];
                if beyond == start {
                    continue;
                }
                let back = turn_degrees(at(start), at(end), at(beyond)) > 90.0;
                let cost = cost + lengths[next] + if back { TURN_BACK_COST } else { 0.0 };
                if cost < best[next] {
                    best[next] = cost;
                    before[next] = Some(leg);
                    open.push(Reached { cost, leg: next });
                }
            }
        }
        None
    }
}

/// Each stretch between two neighbouring points of a chain, both ways.
pub(crate) struct Roads {
    legs: Vec<[usize; 2]>,
    lengths: Vec<f64>,
    /// The stretches that leave each point.
    leaving: Vec<Vec<usize>>,
}

/// Parts joined end to end, before the lines that meet at branches become
/// one chain.
struct Strand {
    points: Vec<(ChainPoint, WorldPoint)>,
    merged: Vec<(ChainPoint, usize)>,
    parts: Vec<Part>,
    /// The parts' ends at the strand's two ends.
    ends: [(Part, u8); 2],
    /// Whether the last point is the first one again.
    closed: bool,
}

/// A part of the network for the chain walk: the saved chain or a
/// committed path, each with two ends (0 and 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Saved,
    Path(usize),
}

impl Network {
    /// The connected parts of the saved chain (chain 0, pieces in travel
    /// order with their world points) and the committed paths. Lines that
    /// meet at branches are one chain, the line of the oldest part first.
    pub fn chains(&self, saved: &[(usize, WorldPoint)]) -> Vec<Chain> {
        let strands = self.strands(saved);
        // The line and the end of it where a branch's other line has it.
        let host = |(part, end): (Part, u8)| -> Option<(usize, usize)> {
            let Part::Path(path) = part else {
                return None;
            };
            let Some(Join::Branch { path: onto }) = self.joins[path][usize::from(end)] else {
                return None;
            };
            let points = &self.paths[path];
            let at = points[if end == 0 { 0 } else { points.len() - 1 }];
            let vertex = self.paths[onto].iter().position(|point| *point == at)?;
            let id = ChainPoint::Built { path: onto, vertex };
            strands.iter().enumerate().find_map(|(index, strand)| {
                position(&strand.points, &strand.merged, id).map(|point| (index, point))
            })
        };
        let hosts: Vec<[Option<(usize, usize)>; 2]> =
            strands.iter().map(|strand| strand.ends.map(host)).collect();
        // The strands that hang together, each under the first of them.
        let mut root: Vec<usize> = (0..strands.len()).collect();
        for (strand, ends) in hosts.iter().enumerate() {
            for (other, _) in ends.iter().flatten() {
                let (a, b) = (root[strand], root[*other]);
                for entry in root.iter_mut().filter(|entry| **entry == a.max(b)) {
                    *entry = a.min(b);
                }
            }
        }
        // The point of a strand that a strand's point is, where it is not
        // its own: at a branch, and where a line closes.
        let original = |mut strand: usize, mut point: usize| loop {
            let last = strands[strand].points.len() - 1;
            if point == last && strands[strand].closed {
                point = 0;
            } else if let Some(end) = [0, last].iter().position(|end| *end == point) {
                match hosts[strand][end] {
                    Some(found) => (strand, point) = found,
                    None => return (strand, point),
                }
            } else {
                return (strand, point);
            }
        };
        let mut chains = Vec::new();
        for first in (0..strands.len()).filter(|strand| root[*strand] == *strand) {
            let members: Vec<usize> = (first..strands.len())
                .filter(|strand| root[*strand] == first)
                .collect();
            let mut index = std::collections::HashMap::new();
            let mut points = Vec::new();
            for &strand in &members {
                for (point, entry) in strands[strand].points.iter().enumerate() {
                    if original(strand, point) == (strand, point) {
                        index.insert((strand, point), points.len());
                        points.push(*entry);
                    }
                }
            }
            let place = |strand: usize, point: usize| index[&original(strand, point)];
            let mut merged = Vec::new();
            let mut lines = Vec::new();
            for &strand in &members {
                let walked = &strands[strand];
                for (point, (id, _)) in walked.points.iter().enumerate() {
                    if original(strand, point) != (strand, point) {
                        merged.push((*id, place(strand, point)));
                    }
                }
                for (id, point) in &walked.merged {
                    merged.push((*id, place(strand, *point)));
                }
                let mut paths: Vec<usize> = walked
                    .parts
                    .iter()
                    .filter_map(|part| match part {
                        Part::Path(path) => Some(*path),
                        Part::Saved => None,
                    })
                    .collect();
                paths.sort_unstable();
                lines.push(Line {
                    points: (0..walked.points.len())
                        .map(|point| place(strand, point))
                        .collect(),
                    paths,
                    saved: walked.parts.contains(&Part::Saved),
                });
            }
            chains.push(Chain {
                points,
                merged,
                lines,
            });
        }
        chains
    }

    /// The parts joined end to end. Each strand runs from its first end in
    /// the order (saved chain, then paths by commit; end 0 before end 1), so
    /// the result is a function of the saved chain and the orders. One that
    /// closes on itself starts at its first part.
    fn strands(&self, saved: &[(usize, WorldPoint)]) -> Vec<Strand> {
        let mut parts = Vec::new();
        if saved.len() >= 2 {
            parts.push(Part::Saved);
        }
        parts.extend((0..self.paths.len()).map(Part::Path));
        let link = |part: Part, end: u8| -> Option<(Part, u8)> {
            match part {
                Part::Path(path) => {
                    let join = self.joins[path][usize::from(end)]?;
                    match join {
                        Join::ChainEnd { piece, .. } => {
                            let first = saved.first()?.0;
                            Some((Part::Saved, if piece == first { 0 } else { 1 }))
                        }
                        Join::CommittedEnd { path, end } => Some((Part::Path(path), end)),
                        Join::Station { .. } | Join::Branch { .. } | Join::Another { .. } => None,
                    }
                }
                Part::Saved => {
                    let piece = saved[if end == 0 { 0 } else { saved.len() - 1 }].0;
                    self.joins.iter().enumerate().find_map(|(path, joins)| {
                        joins.iter().position(|join| {
                                matches!(join, Some(Join::ChainEnd { piece: p, .. }) if *p == piece)
                            })
                            .map(|end| (Part::Path(path), end as u8))
                    })
                }
            }
        };
        // A committed end that a later path joined links back to it.
        let linked = |part: Part, end: u8| -> Option<(Part, u8)> {
            link(part, end).or_else(|| {
                let Part::Path(path) = part else {
                    return None;
                };
                self.joins.iter().enumerate().find_map(|(other, joins)| {
                    joins
                        .iter()
                        .position(|join| *join == Some(Join::CommittedEnd { path, end }))
                        .map(|other_end| (Part::Path(other), other_end as u8))
                })
            })
        };
        let points = |part: Part| -> Vec<(ChainPoint, WorldPoint)> {
            match part {
                Part::Saved => saved
                    .iter()
                    .map(|(piece, at)| (ChainPoint::Saved { piece: *piece }, *at))
                    .collect(),
                Part::Path(path) => self.paths[path]
                    .iter()
                    .enumerate()
                    .map(|(vertex, at)| (ChainPoint::Built { path, vertex }, *at))
                    .collect(),
            }
        };
        let mut visited = Vec::new();
        let mut strands = Vec::new();
        for &part in &parts {
            if visited.contains(&part) {
                continue;
            }
            // Collect the component's two terminal ends; start from the first.
            let mut component = vec![part];
            let mut frontier = vec![part];
            while let Some(current) = frontier.pop() {
                for end in [0, 1] {
                    if let Some((next, _)) = linked(current, end) {
                        if !component.contains(&next) {
                            component.push(next);
                            frontier.push(next);
                        }
                    }
                }
            }
            let start = component
                .iter()
                .flat_map(|part| [(*part, 0u8), (*part, 1u8)])
                .filter(|(part, end)| linked(*part, *end).is_none())
                .min();
            let first = start.unwrap_or((part, 0));
            let (mut current, mut entered) = first;
            let mut walked = Vec::new();
            let mut chain: Vec<(ChainPoint, WorldPoint)> = Vec::new();
            let mut merged = Vec::new();
            loop {
                visited.push(current);
                walked.push(current);
                let mut part_points = points(current);
                if entered == 1 {
                    part_points.reverse();
                }
                let index = chain.len().wrapping_sub(1);
                if let Some(last) = chain.last_mut() {
                    // The shared point: keep the saved piece's id, and the
                    // other id as merged into it.
                    let first = part_points.remove(0);
                    if matches!(first.0, ChainPoint::Saved { .. }) {
                        merged.push((last.0, index));
                        last.0 = first.0;
                    } else {
                        merged.push((first.0, index));
                    }
                }
                chain.extend(part_points);
                match linked(current, 1 - entered) {
                    Some((next, end)) if !visited.contains(&next) => {
                        current = next;
                        entered = end;
                    }
                    _ => break,
                }
            }
            strands.push(Strand {
                points: chain,
                merged,
                parts: walked,
                ends: [first, (current, 1 - entered)],
                closed: start.is_none(),
            });
        }
        strands
    }
}

/// The declared parts of a session's track site that the decoded world does
/// not provide yet: building footprints and the connection points of
/// stations with no attached track. Both are boot inputs (empty by
/// default); a save session derives its footprints from the save's markers
/// ([`crate::site`]); station points are later C5 work.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TrackSite {
    pub footprints: Vec<Footprint>,
    /// Connection points; each target's kind must be
    /// [`TargetKind::StationPoint`].
    pub stations: Vec<SnapTarget>,
}

/// The world a session's track is validated against: its terrain grid, its
/// saved chain and its [`TrackSite`].
#[derive(Debug, Clone, Copy)]
pub struct SessionTrackWorld<'a> {
    /// Whose sines and angles the game goes by.
    pub angles: Angles,
    pub terrain: &'a HeightGrid,
    /// The saved chain's pieces in travel order, with their world points
    /// (the piece anchor `(+12, +16)` read as world `(x, z)`).
    pub chain: &'a [(usize, WorldPoint)],
    pub site: &'a TrackSite,
    /// `None` where building is free.
    pub funds: Option<Funds>,
    /// The game's bridges and the year; `None` where it has none.
    pub bridges: Option<(&'a OpenWater, u32)>,
    /// Where the map's own table has water; `None` in a game that does not ask.
    pub rivers: Option<&'a Rivers>,
    /// Whether that table is what water is, for everybody (`bridges` 2).
    pub by_table: bool,
    /// The company's rights; `None` where anybody builds anywhere.
    pub rights: Option<Rights<'a>>,
    /// The original's prices of track and the map's trees; `None` where track has
    /// one price a unit.
    pub pieces: Option<(Factors, &'a Trees)>,
    /// The railways of other companies.
    pub others: &'a [Railway],
    /// Whether the company may join their track.
    pub shares: bool,
    /// How track is laid.
    pub laying: Laying,
    /// The company's own track, for what a path crosses. `None` for a world that is asked
    /// for no overpass.
    pub network: Option<&'a Network>,
    /// The pieces the scenario still lets the company lay.
    pub track_left: Option<usize>,
    /// What the scenario keeps it from building now.
    pub build_bars: BuildBars,
    /// The steepest ground plain track may lie on, in a game that has a bound.
    pub steepest: Option<f64>,
    /// The ground of the buildings a game drew, where it is in the way.
    pub covered: Option<&'a Covered>,
}

/// Which cells of a map hold open water, by the original's own table
/// (`docs/evidence/terrain-cell-state-v1.md`): a boot input of a game with
/// bridges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenWater {
    /// Row by row, `cols` to a row.
    cells: Vec<bool>,
    cols: usize,
}

impl OpenWater {
    /// The cells' own table, `None` unless it is whole rows of `cols`.
    pub fn new(cells: Vec<bool>, cols: usize) -> Option<OpenWater> {
        (cols > 0 && cells.len().is_multiple_of(cols)).then_some(OpenWater { cells, cols })
    }

    /// All water open: the rule for a map that does not say.
    pub fn everywhere() -> OpenWater {
        OpenWater {
            cells: Vec::new(),
            cols: 1,
        }
    }

    fn at(&self, row: usize, col: usize) -> bool {
        self.cells.is_empty()
            || (col < self.cols && self.cells.get(row * self.cols + col) == Some(&true))
    }

    /// The table as text for a digest.
    pub(crate) fn canonical(&self) -> String {
        let bytes: Vec<u8> = self.cells.iter().map(|open| u8::from(*open)).collect();
        let digest = rt3_kit::save::sha256(&bytes);
        let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
        format!("{} {} {hex}", self.cols, self.cells.len())
    }
}

/// Which cells of a map its own table calls water, at whatever height they lie: a shore
/// class, or the flag of a river (`0x00449980`, `docs/evidence/terrain-cell-state-v1.md`).
/// A boot input of a game whose rivals lay track by it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rivers {
    /// Row by row, `cols` to a row: whether it has a shore class, and the flag.
    cells: Vec<[bool; 2]>,
    cols: usize,
}

impl Rivers {
    /// `None` unless it is whole rows of `cols`.
    pub fn new(cells: Vec<[bool; 2]>, cols: usize) -> Option<Rivers> {
        (cols > 0 && cells.len().is_multiple_of(cols)).then_some(Rivers { cells, cols })
    }

    fn at(&self, [x, z]: WorldPoint) -> [bool; 2] {
        let (col, row) = (x / TERRAIN_CELL_UNITS, z / TERRAIN_CELL_UNITS);
        if !(col >= 0.0 && row >= 0.0 && col < self.cols as f64) {
            return [false; 2];
        }
        let cell = self.cells.get(row as usize * self.cols + col as usize);
        cell.copied().unwrap_or_default()
    }

    /// Whether a point is in water of either kind.
    pub fn is_water(&self, at: WorldPoint) -> bool {
        self.at(at).contains(&true)
    }

    /// Whether the cell of a point has a shore class, which keeps stations off the cells
    /// about it (`0x004499c0`). The flag alone does not.
    pub fn is_shore(&self, at: WorldPoint) -> bool {
        self.at(at)[0]
    }

    /// Whether one of the cells a building's corners span, or one beside them, has a shore
    /// class.
    pub(crate) fn is_shore_about(&self, polygon: &[WorldPoint]) -> bool {
        let span = |axis: usize| {
            let all = polygon
                .iter()
                .map(|corner| corner[axis] / TERRAIN_CELL_UNITS);
            let low = all.clone().fold(f64::INFINITY, f64::min).floor() as i64 - 1;
            low..=all.fold(f64::NEG_INFINITY, f64::max).floor() as i64 + 1
        };
        let middle = |cell: i64| (cell as f64 + 0.5) * TERRAIN_CELL_UNITS;
        span(1).any(|row| span(0).any(|col| self.is_shore([middle(col), middle(row)])))
    }

    /// The table as text for a digest.
    pub(crate) fn canonical(&self) -> String {
        let byte = |cell: &[bool; 2]| u8::from(cell[0]) + 2 * u8::from(cell[1]);
        let bytes: Vec<u8> = self.cells.iter().map(byte).collect();
        let digest = rt3_kit::save::sha256(&bytes);
        let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
        format!("{} {} {hex}", self.cols, self.cells.len())
    }
}

impl SessionTrackWorld<'_> {
    /// The cell under `at` and the fractional offsets in it, if the point
    /// lies on the grid.
    fn cell(&self, at: WorldPoint) -> Option<(usize, usize, f64, f64)> {
        let (col, row) = (at[0] / TERRAIN_CELL_UNITS, at[1] / TERRAIN_CELL_UNITS);
        let inside = |value: f64, count: usize| {
            value.is_finite() && value >= 0.0 && value < count.saturating_sub(1) as f64
        };
        if !inside(row, self.terrain.rows) || !inside(col, self.terrain.cols) {
            return None;
        }
        Some((row as usize, col as usize, row.fract(), col.fract()))
    }

    /// The three corners of the triangle under a point: the decoded sampler
    /// splits each cell along the diagonal from `(row, col)` to
    /// `(row + 1, col + 1)`.
    fn triangle(&self, r: usize, c: usize, v: f64, u: f64) -> [f64; 3] {
        let get = |r, c| f64::from(self.terrain.get(r, c));
        let side = if u >= v { get(r, c + 1) } else { get(r + 1, c) };
        [get(r, c), side, get(r + 1, c + 1)]
    }
}

impl TrackWorld for SessionTrackWorld<'_> {
    fn angles(&self) -> Angles {
        self.angles
    }
    fn targets(&self) -> Vec<SnapTarget> {
        let last = self.chain.len().saturating_sub(1);
        let mut targets = self.site.stations.clone();
        for (index, (piece, at)) in self.chain.iter().enumerate() {
            let piece = *piece;
            targets.push(SnapTarget {
                at: *at,
                kind: if index == 0 || index == last {
                    TargetKind::ChainEnd { piece, chain: 0 }
                } else {
                    TargetKind::InteriorPiece { piece, chain: 0 }
                },
            });
        }
        targets
    }

    /// Consecutive pieces of the saved chain, in travel order.
    fn saved_legs(&self) -> Vec<[SnapTarget; 2]> {
        let targets: Vec<SnapTarget> = self
            .targets()
            .into_iter()
            .filter(|target| !matches!(target.kind, TargetKind::StationPoint { .. }))
            .collect();
        targets.windows(2).map(|pair| [pair[0], pair[1]]).collect()
    }

    fn inside_map(&self, at: WorldPoint) -> bool {
        self.cell(at).is_some()
    }

    /// Declared point rule (design, validation table): water if any corner
    /// of the triangle under the point is water by the terrain PNG's rule
    /// (height 0 or NaN). A point off the grid counts as water.
    fn is_water(&self, at: WorldPoint) -> bool {
        let Some((r, c, v, u)) = self.cell(at) else {
            return true;
        };
        if let Some(table) = self.water_table() {
            return table.is_water(at);
        }
        if self.laying.rivers && self.is_river(at) {
            return true;
        }
        self.triangle(r, c, v, u)
            .iter()
            .any(|height| height.is_nan() || *height == 0.0)
    }

    fn is_river(&self, at: WorldPoint) -> bool {
        self.rivers.is_some_and(|rivers| rivers.is_water(at))
    }

    fn water_table(&self) -> Option<&Rivers> {
        self.rivers.filter(|_| self.by_table)
    }

    /// The decoded sampler's plane height; 0 off the grid.
    fn height(&self, at: WorldPoint) -> f64 {
        let Some((r, c, v, u)) = self.cell(at) else {
            return 0.0;
        };
        let [start, side, end] = self.triangle(r, c, v, u);
        start + u.max(v) * (side - start) + u.min(v) * (end - side)
    }

    fn footprints(&self) -> Vec<Footprint> {
        self.site.footprints.clone()
    }

    fn bridge_year(&self) -> Option<u32> {
        self.bridges.map(|(_, year)| year)
    }

    fn is_open_water(&self, at: WorldPoint) -> bool {
        match (self.bridges, self.cell(at)) {
            (Some((open, _)), Some((row, col, _, _))) => open.at(row, col),
            _ => true,
        }
    }

    fn funds(&self) -> Option<Funds> {
        self.funds
    }

    fn piece_factors(&self) -> Option<Factors> {
        self.pieces.map(|(factors, _)| factors)
    }

    fn trees(&self, at: WorldPoint) -> u8 {
        match (self.pieces, self.cell(at)) {
            (Some((_, trees)), Some((row, col, _, _))) => trees.at(row, col),
            _ => 0,
        }
    }

    fn no_rights(&self, at: WorldPoint) -> Option<NoRights> {
        self.rights?.lacking(at)
    }

    fn has_borders(&self) -> bool {
        self.rights.is_some_and(|rights| !rights.everywhere())
    }
    fn others(&self) -> &[Railway] {
        self.others
    }
    fn shares_track(&self) -> bool {
        self.shares
    }

    fn laying(&self) -> Laying {
        self.laying
    }

    fn crossings(&self, points: &[WorldPoint]) -> Vec<Crossing> {
        let network = self.network;
        network.map_or_else(Vec::new, |network| network.crossings(points, self))
    }

    fn decks(&self, points: &[WorldPoint]) -> Vec<Deck> {
        laying::decks(points, self)
    }

    fn valleys(&self, points: &[WorldPoint]) -> Vec<Deck> {
        laying::valleys(points, self)
    }

    fn track_left(&self) -> Option<usize> {
        self.track_left
    }
    fn build_bars(&self) -> BuildBars {
        self.build_bars
    }
    fn steepest(&self) -> Option<f64> {
        self.steepest
    }
    fn building_at(&self, at: WorldPoint) -> Option<(usize, &str)> {
        self.covered?.at(at)
    }
    fn has_obstacles(&self) -> bool {
        self.covered.is_some()
    }
}

/// The rules a draft must already meet while it is being laid: every rule
/// except the end in water, the minimum length and topology, which only a
/// commit can settle.
pub fn validate_prefix(points: &[WorldPoint], world: &dyn TrackWorld) -> Result<(), Refusal> {
    validate_geometry(points, world, false)
}

/// The geometric rules, in the design's table order: map, water, buildings,
/// grade, turns, length, self-overlap.
/// With `full`, the end in water and the minimum length are checked too.
fn validate_geometry(
    points: &[WorldPoint],
    world: &dyn TrackWorld,
    full: bool,
) -> Result<(), Refusal> {
    if let Some(point) = points.iter().position(|p| !world.inside_map(*p)) {
        return Err(Refusal::OutsideMap { point });
    }
    let ends: &[usize] = if full { &[0, points.len() - 1] } else { &[0] };
    for &point in ends {
        if world.is_water(points[point]) {
            return Err(Refusal::InWater { point });
        }
    }
    let mut middles = piece_middles(points).into_iter();
    if let Some(none) = middles.find_map(|at| world.no_rights(at)) {
        return Err(Refusal::NoRights(none));
    }
    let footprints = world.footprints();
    for (segment, pair) in points.windows(2).enumerate() {
        for footprint in &footprints {
            if segment_crosses_polygon(pair[0], pair[1], &footprint.polygon) {
                return Err(Refusal::CrossesFootprint {
                    slot: footprint.slot,
                    building_type: footprint.building_type.clone(),
                    provenance: footprint.provenance,
                    segment,
                });
            }
        }
    }
    if let Some((segment, (slot, building_type))) = building_in_the_way(points, world) {
        return Err(Refusal::CrossesFootprint {
            slot,
            building_type,
            provenance: Provenance::Declared,
            segment,
        });
    }
    for (index, triple) in points.windows(3).enumerate() {
        let degrees = turn_degrees(triple[0], triple[1], triple[2]);
        // The search's own corners are of just that angle, but for rounding.
        if degrees > MAX_TURN_DEGREES + 1e-6 {
            return Err(Refusal::TooSharp {
                vertex: index + 1,
                degrees,
            });
        }
    }
    let length: f64 = points.windows(2).map(|p| distance(p[0], p[1])).sum();
    if full && length < MIN_TRACK_LENGTH {
        return Err(Refusal::TooShort { length });
    }
    if length > MAX_TRACK_LENGTH {
        return Err(Refusal::TooLong { length });
    }
    if let Some((at, grade)) = crate::bridge::too_steep(points, world) {
        return Err(Refusal::TooSteep { at, grade });
    }
    let segments = points.len().saturating_sub(1);
    for i in 0..segments {
        for j in i + 2..segments {
            if segments_intersect(points[i], points[i + 1], points[j], points[j + 1]) {
                return Err(Refusal::SelfOverlap { segments: [i, j] });
            }
        }
    }
    Ok(())
}

/// The steepest grade between consecutive samples along a segment, sampled
/// at most `BUILD_STEP_UNITS` apart.
pub fn steepest_grade(a: WorldPoint, b: WorldPoint, world: &dyn TrackWorld) -> f64 {
    let length = distance(a, b);
    let steps = (length / BUILD_STEP_UNITS).ceil().max(1.0) as usize;
    let at = |i: usize| {
        let t = i as f64 / steps as f64;
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
    };
    let run = length / steps as f64;
    if run == 0.0 {
        return 0.0;
    }
    (0..steps)
        .map(|i| (world.height(at(i + 1)) - world.height(at(i))).abs() / run)
        .fold(0.0, f64::max)
}

/// The turn at `b` between `a→b` and `b→c`, in degrees (0 is straight on).
pub fn turn_degrees(a: WorldPoint, b: WorldPoint, c: WorldPoint) -> f64 {
    let u = [b[0] - a[0], b[1] - a[1]];
    let v = [c[0] - b[0], c[1] - b[1]];
    let cross = u[0] * v[1] - u[1] * v[0];
    let dot = u[0] * v[0] + u[1] * v[1];
    crate::exact::angle_between(cross, dot).to_degrees()
}

fn orientation(a: WorldPoint, b: WorldPoint, c: WorldPoint) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn on_segment(a: WorldPoint, b: WorldPoint, p: WorldPoint) -> bool {
    p[0] >= a[0].min(b[0])
        && p[0] <= a[0].max(b[0])
        && p[1] >= a[1].min(b[1])
        && p[1] <= a[1].max(b[1])
}

/// Whether two closed segments share a point (touching counts).
pub fn segments_intersect(a: WorldPoint, b: WorldPoint, c: WorldPoint, d: WorldPoint) -> bool {
    if far_apart(&[a, b], &[c, d], 0.0) {
        return false;
    }
    let (o1, o2) = (orientation(a, b, c), orientation(a, b, d));
    let (o3, o4) = (orientation(c, d, a), orientation(c, d, b));
    if ((o1 > 0.0 && o2 < 0.0) || (o1 < 0.0 && o2 > 0.0))
        && ((o3 > 0.0 && o4 < 0.0) || (o3 < 0.0 && o4 > 0.0))
    {
        return true;
    }
    (o1 == 0.0 && on_segment(a, b, c))
        || (o2 == 0.0 && on_segment(a, b, d))
        || (o3 == 0.0 && on_segment(c, d, a))
        || (o4 == 0.0 && on_segment(c, d, b))
}

/// The point of segment `a→b` nearest to `p`.
pub fn nearest_on_segment(p: WorldPoint, a: WorldPoint, b: WorldPoint) -> WorldPoint {
    let d = [b[0] - a[0], b[1] - a[1]];
    let length2 = d[0] * d[0] + d[1] * d[1];
    if length2 == 0.0 {
        return a;
    }
    let t = (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / length2).clamp(0.0, 1.0);
    [a[0] + d[0] * t, a[1] + d[1] * t]
}

/// The segment of a polyline nearest to `at`, and how far away it is.
fn nearest_segment(points: &[WorldPoint], at: WorldPoint) -> (usize, f64) {
    points
        .windows(2)
        .map(|pair| distance(nearest_on_segment(at, pair[0], pair[1]), at))
        .enumerate()
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .expect("a path has a segment")
}

/// Whether a point lies inside a polygon (even-odd rule).
pub fn inside_polygon(p: WorldPoint, polygon: &[WorldPoint]) -> bool {
    let mut inside = false;
    let n = polygon.len();
    for i in 0..n {
        let (a, b) = (polygon[i], polygon[(i + 1) % n]);
        if (a[1] > p[1]) != (b[1] > p[1]) {
            let x = a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1]);
            if p[0] < x {
                inside = !inside;
            }
        }
    }
    inside
}

/// Whether the boxes round two sets of points lie clearly apart, by more than `reach` and a
/// unit: most of what a long railway asks of two things is answered by that.
pub(crate) fn far_apart(a: &[WorldPoint], b: &[WorldPoint], reach: f64) -> bool {
    let sides = |points: &[WorldPoint], axis: usize| {
        points
            .iter()
            .fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], at| {
                [low.min(at[axis]), high.max(at[axis])]
            })
    };
    (0..2).any(|axis| {
        let ([a0, a1], [b0, b1]) = (sides(a, axis), sides(b, axis));
        a0 > b1 + reach + 1.0 || b0 > a1 + reach + 1.0
    })
}

/// Whether a segment touches a polygon: crosses or touches an edge, or lies
/// inside it.
pub fn segment_crosses_polygon(a: WorldPoint, b: WorldPoint, polygon: &[WorldPoint]) -> bool {
    if far_apart(&[a, b], polygon, 0.0) {
        return false;
    }
    let n = polygon.len();
    (0..n).any(|i| segments_intersect(a, b, polygon[i], polygon[(i + 1) % n]))
        || inside_polygon(a, polygon)
        || inside_polygon(b, polygon)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 3 × 3 corner grid (two cells a side) with one water corner at
    /// row 0, column 1.
    fn grid() -> HeightGrid {
        let heights = vec![10.0, 0.0, 10.0, 20.0, 30.0, 10.0, 10.0, 10.0, 10.0];
        HeightGrid {
            offset: 0,
            rows: 3,
            cols: 3,
            nan_cells: 0,
            zero_cells: 1,
            heights,
        }
    }

    fn with_world<T>(check: impl FnOnce(&SessionTrackWorld) -> T) -> T {
        let terrain = grid();
        let site = TrackSite::default();
        let world = SessionTrackWorld {
            angles: Angles::Rounded,
            funds: None,
            bridges: None,
            rivers: None,
            by_table: false,
            rights: None,
            others: &[],
            shares: false,
            pieces: None,
            terrain: &terrain,
            chain: &[],
            site: &site,
            laying: Laying::default(),
            network: None,
            track_left: None,
            build_bars: BuildBars::default(),
            steepest: None,
            covered: None,
        };
        check(&world)
    }

    #[test]
    fn the_terrain_rules_follow_the_decoded_sampler() {
        let at = |col: f64, row: f64| [col * TERRAIN_CELL_UNITS, row * TERRAIN_CELL_UNITS];
        with_world(|world| {
            // Bounds: the grid's corner rows and columns, the last excluded.
            assert!(world.inside_map(at(0.0, 0.0)));
            assert!(world.inside_map(at(1.99, 1.99)));
            assert!(!world.inside_map(at(2.0, 1.0)));
            assert!(!world.inside_map(at(-0.01, 1.0)));
            assert!(!world.inside_map([f64::NAN, 0.0]));
            // Water: the triangle above the diagonal of cell (0, 0) holds
            // the water corner (0, 1); the one below does not.
            assert!(world.is_water(at(0.6, 0.2)));
            assert!(!world.is_water(at(0.2, 0.6)));
            assert!(world.is_water(at(2.5, 0.5)), "off the grid");
            // A NaN corner is water as well.
            let mut terrain = grid();
            terrain.heights[1] = f32::NAN;
            let site = TrackSite::default();
            let nan = SessionTrackWorld {
                angles: Angles::Rounded,
                funds: None,
                bridges: None,
                rivers: None,
                by_table: false,
                rights: None,
                others: &[],
                shares: false,
                pieces: None,
                terrain: &terrain,
                chain: &[],
                site: &site,
                laying: Laying::default(),
                network: None,
                track_left: None,
                build_bars: BuildBars::default(),
                steepest: None,
                covered: None,
            };
            assert!(nan.is_water(at(0.6, 0.2)));
            assert!(!nan.is_water(at(0.2, 0.6)));
            // Height: the plane through the triangle's corners.
            assert_eq!(world.height(at(0.0, 0.0)), 10.0);
            assert_eq!(world.height(at(1.0, 1.0)), 30.0);
            assert_eq!(world.height(at(0.0, 0.5)), 15.0);
            // (u, v) = (0.5, 0.25): above the diagonal, corners 10, 0, 30.
            assert!((world.height(at(0.5, 0.25)) - 12.5).abs() < 1e-9);
            assert_eq!(world.height(at(5.0, 5.0)), 0.0, "off the grid");
        });
    }

    #[test]
    fn segments_intersect_handles_points_and_collinear_segments() {
        let (a, b) = ([0.0, 0.0], [10.0, 0.0]);
        // A point segment on, at the end of, and off a segment.
        assert!(segments_intersect(a, b, [5.0, 0.0], [5.0, 0.0]));
        assert!(segments_intersect(a, b, b, b));
        assert!(!segments_intersect(a, b, [5.0, 1.0], [5.0, 1.0]));
        // Two coincident points, and two distinct ones.
        assert!(segments_intersect(a, a, a, a));
        assert!(!segments_intersect(a, a, b, b));
        // Collinear overlapping, touching end to end, and apart.
        assert!(segments_intersect(a, b, [5.0, 0.0], [15.0, 0.0]));
        assert!(segments_intersect(a, b, b, [20.0, 0.0]));
        assert!(!segments_intersect(a, b, [11.0, 0.0], [20.0, 0.0]));
        // Crossing and parallel.
        assert!(segments_intersect(a, b, [5.0, -5.0], [5.0, 5.0]));
        assert!(!segments_intersect(a, b, [0.0, 1.0], [10.0, 1.0]));
    }
}
