//! Service towers and maintenance sheds (`docs/evidence/service-buildings-v1.md`): what a
//! company builds beside its track so that trains find water, sand and oil. In a game with
//! them a station gives a train nothing; before, every station served.

use crate::bridge::PIECE;
use crate::exact::Angles;
use crate::site::rectangle_by;
use crate::standing::Service;
use crate::track::{
    building_under, crossed_owner, distance, polygons_overlap, segment_crosses_polygon, Network,
    StationRefusal, TrackSpot, TrackWorld, WorldPoint, CONTACT_TOLERANCE,
};

/// The version of these rules a new game is started with.
pub const SERVICES_VERSION: u32 = 1;

/// Dollars, from the installation's `Maintenance Facility.bca` and `Service Tower.bca`.
pub const SHED: f64 = 100_000.0;
pub const TOWER: f64 = 30_000.0;

/// Declared: the footprint of one that was built has this slot plus its place among the
/// company's buildings.
pub const BUILT_SERVICE_BASE: usize = 700_000;

/// The original asks for a piece with neither a building nor a junction, on it or on those
/// beside it (`0x00417b40`).
const APART: f64 = 2.0 * PIECE;
/// The most a tower's track may rise over a piece: 5.5 % as the original shows it
/// (`0x004197e0`).
const MOST_RISE: f64 = 0.055 / 0.005_092_8;
/// How far the ground about a tower may lie under its track and over it (the same).
const UNDER: f64 = 42.0;
const OVER: f64 = 12.0;

/// What a company builds for its trains.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Serves {
    /// Water and sand.
    Tower,
    /// Oil.
    Shed,
}

impl Serves {
    pub const ALL: [Serves; 2] = [Serves::Tower, Serves::Shed];

    /// Its name in an order.
    pub fn name(self) -> &'static str {
        match self {
            Serves::Tower => "tower",
            Serves::Shed => "shed",
        }
    }

    pub fn named(name: &str) -> Option<Serves> {
        Serves::ALL.into_iter().find(|one| one.name() == name)
    }

    /// The original's name of it.
    pub fn title(self) -> &'static str {
        match self {
            Serves::Tower => "Service Tower",
            Serves::Shed => "Maintenance Facility",
        }
    }

    /// The building's type in the installation.
    pub fn building_type(self) -> &'static str {
        match self {
            Serves::Tower => "ServiceTower",
            Serves::Shed => "Maintenance",
        }
    }

    pub fn price(self) -> f64 {
        match self {
            Serves::Tower => TOWER,
            Serves::Shed => SHED,
        }
    }

    pub fn service(self) -> Service {
        match self {
            Serves::Tower => Service::Tower,
            Serves::Shed => Service::Shed,
        }
    }

    /// Where its track lies on the building's local Z (`docs/evidence/rail-v1.md`).
    fn track_offset(self) -> f64 {
        match self {
            Serves::Tower => 28.75,
            Serves::Shed => -24.95,
        }
    }

    /// What of its type's grid is no lane, by the half.
    fn half_extent(self) -> [f64; 2] {
        match self {
            Serves::Tower => [32.6, 24.9],
            Serves::Shed => [51.75, 53.7],
        }
    }

    pub fn polygon(self, at: WorldPoint, heading: f64) -> Vec<WorldPoint> {
        self.polygon_by(Angles::Rounded, at, heading)
    }

    /// The same by a game's own angles, as the next with this ending.
    pub(crate) fn polygon_by(
        self,
        angles: Angles,
        at: WorldPoint,
        heading: f64,
    ) -> Vec<WorldPoint> {
        rectangle_by(angles, at, heading, self.half_extent())
    }

    /// Its centre and heading beside a place on the track, or on the other side.
    pub fn beside(self, spot: &TrackSpot, flipped: bool) -> (WorldPoint, f64) {
        self.beside_by(Angles::Rounded, spot, flipped)
    }

    pub(crate) fn beside_by(
        self,
        angles: Angles,
        spot: &TrackSpot,
        flipped: bool,
    ) -> (WorldPoint, f64) {
        let way = if flipped { -1.0 } else { 1.0 };
        let [x, z] = spot.along.map(|part| part * way);
        let heading = angles.atan2(-z, x);
        let (sin, cos) = angles.sin_cos(heading);
        let off = self.track_offset();
        let at = [spot.at[0] - off * sin, spot.at[1] - off * cos];
        (at, heading)
    }
}

/// How many of them the original's companies put along a line of so many pieces
/// (`0x0040414e`): one at least.
pub fn along_a_line(serves: Serves, pieces: usize, year: i32) -> usize {
    let apart = match serves {
        Serves::Tower if year < 1950 => 37.0,
        Serves::Tower => 30.0,
        Serves::Shed => 47.0,
    };
    ((pieces as f64 / 2.8 / apart) as usize).max(1)
}

/// Where the original's companies put `count` of a kind along a line of so many pieces,
/// `others` of the other kind beside them, by the piece (`0x00402cb0`): spread evenly, but
/// where there are as many of both the sheds 15 % of the way back and the towers 5 % on.
pub fn places_along(serves: Serves, count: usize, others: usize, pieces: usize) -> Vec<usize> {
    let apart = pieces / (count + 1);
    let moved = match (count == others && pieces > 35, serves) {
        (false, _) => 1.0,
        (true, Serves::Shed) => 0.85,
        (true, Serves::Tower) => 1.05,
    };
    let at = |index: usize| ((index * apart) as f64 * moved) as usize;
    (1..=count).map(at).collect()
}

/// What a train finds at a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Supply {
    /// Water and sand.
    pub water: bool,
    pub oil: bool,
}

impl Supply {
    pub const ALL: Supply = Supply {
        water: true,
        oil: true,
    };

    pub fn of(service: Service) -> Supply {
        Supply {
            water: service == Service::Tower,
            oil: service == Service::Shed,
        }
    }

    pub fn has(self, serves: Serves) -> bool {
        match serves {
            Serves::Tower => self.water,
            Serves::Shed => self.oil,
        }
    }

    pub fn and(self, other: Supply) -> Supply {
        Supply {
            water: self.water || other.water,
            oil: self.oil || other.oil,
        }
    }
}

/// Checks one of the two on the track of path `path` at `at`, all but its price: the
/// building's centre and heading. `taken` are the places on the track where a station or
/// another of them stands.
pub fn check_service(
    world: &dyn TrackWorld,
    network: &Network,
    serves: Serves,
    (path, at): (usize, WorldPoint),
    flipped: bool,
    taken: &[WorldPoint],
) -> Result<(WorldPoint, f64), StationRefusal> {
    crate::track::allows_stations(world)?;
    if !at.iter().all(|value| value.is_finite()) {
        return Err(StationRefusal::BadPlacement);
    }
    let spot = network.spot_on(path, at);
    let spot = spot.filter(|spot| distance(spot.at, at) <= CONTACT_TOLERANCE);
    let spot = spot.ok_or(StationRefusal::NotOnTrack)?;
    if network.is_raised(path, at, world) {
        return Err(StationRefusal::TrackRaised);
    }
    let near = |other: &WorldPoint| distance(*other, at) < APART;
    if taken.iter().any(near) || network.junctions().iter().any(near) {
        return Err(StationRefusal::NearAnother);
    }
    let (centre, heading) = serves.beside_by(world.angles(), &TrackSpot { at, ..spot }, flipped);
    let polygon = serves.polygon_by(world.angles(), centre, heading);
    let probes: Vec<WorldPoint> = polygon.iter().copied().chain([centre, at]).collect();
    if probes.iter().any(|point| !world.inside_map(*point)) {
        return Err(StationRefusal::OutsideMap);
    }
    if probes.iter().any(|point| world.is_water(*point)) {
        return Err(StationRefusal::InWater);
    }
    if serves == Serves::Tower {
        let beside = |way: f64| {
            let off = way * PIECE / 2.0;
            world.height([at[0] + spot.along[0] * off, at[1] + spot.along[1] * off])
        };
        let track = world.height(at);
        let about = polygon.iter().map(|point| world.height(*point) - track);
        let uneven = |over: f64| !(-UNDER..=OVER).contains(&over);
        if (beside(1.0) - beside(-1.0)).abs() > MOST_RISE || about.into_iter().any(uneven) {
            return Err(StationRefusal::TooSteep);
        }
    }
    if let Some(none) = world.no_rights(at) {
        return Err(StationRefusal::NoRights(none));
    }
    if let Some((slot, building_type)) = building_under(&polygon, world) {
        return Err(StationRefusal::OverlapsBuilding {
            slot,
            building_type,
        });
    }
    for footprint in world.footprints() {
        if polygons_overlap(&polygon, &footprint.polygon) {
            let slot = footprint.slot;
            return Err(if slot >= crate::session::BUILT_STATION_BASE {
                StationRefusal::OverlapsStation { slot }
            } else {
                StationRefusal::OverlapsBuilding {
                    slot,
                    building_type: footprint.building_type,
                }
            });
        }
    }
    // The shed stands over its own track; nothing else may run under either.
    let across = |a: WorldPoint, b: WorldPoint| segment_crosses_polygon(a, b, &polygon);
    if let Some(path) = network.crossed_beside(path, across) {
        return Err(StationRefusal::OverlapsTrack { path });
    }
    match crossed_owner(world, &polygon, across) {
        Some(owner) => Err(StationRefusal::OverlapsOthersTrack { owner }),
        None => Ok((centre, heading)),
    }
}
