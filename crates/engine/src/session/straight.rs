//! How a rival's line is planned the way the original lays one (`rivals` 8, #538): the
//! station of a town has one place for each axis its track may leave by, and the way falls
//! where [`crate::straight`] says. What cannot be laid so is given up.

use std::iter::once;

use super::builders::{Parts, Planned};
use super::Session;
use crate::bridge::PIECE;
use crate::builders::stub_reach;
use crate::laying::{BridgeChoice, Laying, Tunnels};
use crate::route::Lines;
use crate::straight::{self, Bend, End, Stub};
use crate::territory::piece_middles;
use crate::track::{
    distance, path_length, station_polygon_by, station_track_by, BuildTrackPath, Contact,
    Footprint, Join, Provenance, TrackWorld, WorldPoint, MOST_ON_TRACK, STATION_TRACK_OFFSET,
    STATION_TYPE, TERRAIN_CELL_UNITS as CELL,
};

/// How a computer lays track (`0x00402cb0`): on wood, with tunnels at *Average*, over the
/// lines of others.
const LAYING: Laying = Laying {
    double: false,
    bridge: BridgeChoice::Wood,
    tunnels: Tunnels::Average,
    // At *Average* since `rivals` 13.
    valleys: Tunnels::Never,
    overpasses: true,
    // The original's lay a wire where nothing but electric locomotives is on sale
    // (`0x00402d5f`), which no map has.
    electric: false,
    rivers: false,
};
/// How far ground that a building holds may lie from the mean of all that is held about a
/// new station (`0x00415020`).
const MOST_LEVELLED: f64 = 40.0;
/// How many places on its railway a company leaves for a town from, and how far apart they
/// lie at least, in cells along either axis (`0x004046a0`).
const LEAVES: usize = 3;
const LEAVES_APART: f64 = 6.0;
/// So far from every town's marker lies a piece that a line may leave from, in cells
/// (`0x005cfdd4`, a square).
const CLEAR_OF_TOWNS: f64 = 6.4;
/// An end is at a town within this part of the town's reach (`0x005c8640`).
const STUB_AT_AN_END: f64 = 0.8;
/// Of two places on a railway its free end is taken where the squares of the ways, in
/// cells, are so near: this times the end's less that.
const END_COUNTS: [f64; 2] = [0.94, 15.0];

/// Where new track may join what is there, and the ways it can leave in.
struct Place {
    at: WorldPoint,
    join: Join,
    ways: Vec<WorldPoint>,
}

impl Place {
    /// The way that leads best to a place.
    fn toward(&self, to: WorldPoint) -> End {
        let on = |way: &WorldPoint| way[0] * (to[0] - self.at[0]) + way[1] * (to[1] - self.at[1]);
        let best = self.ways.iter().max_by(|a, b| on(a).total_cmp(&on(b)));
        (self.at, *best.expect("track leaves some way"))
    }
}

fn squared(length: f64) -> f64 {
    length * length
}

impl Session {
    pub(super) fn lays_straight(&self) -> bool {
        let rivals = self.rivals.as_ref();
        rivals.is_some_and(|rivals| rivals.start.lays_straight())
    }

    /// How a rival lays track in this game.
    fn rivals_laying(&self) -> Laying {
        Laying {
            rivers: self.rivers.is_some(),
            valleys: match &self.rivals {
                Some(rivals) if rivals.start.cross_valleys() => Tunnels::Average,
                _ => LAYING.valleys,
            },
            ..LAYING
        }
    }

    /// The stub a new line has out of a town.
    fn stub_of(&self, town: usize, toward: WorldPoint) -> Stub {
        let marker = self.places[town].at;
        let freight = self.freight();
        let houses = freight.and_then(|freight| freight.town_houses(marker.map(|at| at / CELL)));
        let (_, buildings) = houses.unwrap_or_default();
        Stub::new(marker, toward, stub_reach(buildings) * CELL)
    }

    /// Where the station of a stub stands and how it is turned.
    fn stands_by(stub: &Stub) -> (WorldPoint, f64) {
        use std::f64::consts::{FRAC_PI_2, PI};
        let [x, z] = stub.side;
        let at = [
            stub.stop[0] + x * STATION_TRACK_OFFSET,
            stub.stop[1] + z * STATION_TRACK_OFFSET,
        ];
        let heading = match (x < 0.0, x > 0.0, z < 0.0) {
            (true, ..) => FRAC_PI_2,
            (_, true, _) => 3.0 * FRAC_PI_2,
            (_, _, true) => 0.0,
            _ => PI,
        };
        (at, heading)
    }

    /// Whether a town's one place takes a station (`0x004197e0`): nothing in its way, no
    /// water in the cells about it, and no ground there that a building holds at another
    /// height. Declared: a building's body is the terrain cell about its middle, and that of
    /// a town's own building is not in the way. The original's towns keep these places free
    /// but for two of 176, and the engine's do not know of them.
    fn place_takes_a_station(&self, at: WorldPoint, heading: f64) -> bool {
        if self.check_trackside_station(at, heading).is_err() {
            return false;
        }
        let world = self.track_world();
        let polygon = station_polygon_by(self.angles, at, heading);
        let side = |axis: usize| {
            let all = polygon.iter().map(|corner| corner[axis] / CELL);
            let low = all.clone().fold(f64::INFINITY, f64::min);
            (low, all.fold(f64::NEG_INFINITY, f64::max))
        };
        let (x, z) = (side(0), side(1));
        let cells = |(low, high): (f64, f64)| low.floor() as i32 - 1..=high.floor() as i32 + 1;
        for row in cells(z) {
            for col in cells(x) {
                let middle = [col, row].map(|at| (f64::from(at) + 0.5) * CELL);
                // In a game that goes by the table a station's own rules have this.
                let shore = self.rivers.as_ref().is_some_and(|all| all.is_shore(middle));
                if !world.inside_map(middle) || world.is_water(middle) || shore {
                    return false;
                }
            }
        }
        // Nor does it stand by a bridge, and its own track would need one (`0x00494240`).
        let pieces = piece_middles(&station_track_by(self.angles, at, heading));
        if pieces.into_iter().any(|at| world.is_river(at)) {
            return false;
        }
        let Some(freight) = self.freight() else {
            return true;
        };
        // The corners of the cells under the station, of which some are held.
        let corners = [x, z].map(|(low, high)| (low.floor(), high.floor() + 1.0));
        let mut held: Vec<(i32, i32)> = Vec::new();
        for (_, building) in freight.standing() {
            let body = [building.x, building.z].map(|at| (at - 0.5, at + 0.5));
            let own = body.map(|(low, high)| (low.floor(), high.floor() + 1.0));
            let both = [0, 1].map(|axis| {
                let from = own[axis].0.max(corners[axis].0) as i32;
                from..=own[axis].1.min(corners[axis].1) as i32
            });
            for row in both[1].clone() {
                held.extend(both[0].clone().map(|col| (col, row)));
            }
        }
        held.sort_unstable();
        held.dedup();
        let height =
            |(col, row): &(i32, i32)| world.height([*col, *row].map(|at| f64::from(at) * CELL));
        let heights: Vec<f64> = held.iter().map(height).collect();
        let mean = heights.iter().sum::<f64>() / heights.len().max(1) as f64;
        heights.iter().all(|at| (at - mean).abs() <= MOST_LEVELLED)
    }

    /// Where the railway that station `id` is on may be left for a town, best first.
    /// An end at a town is no way out since `rivals` 11: it has no ways, and takes the turn of
    /// a place that would have some.
    fn leaves_for(&self, id: usize, town: WorldPoint) -> Vec<Place> {
        let rivals = self.rivals.as_ref();
        let by_the_piece = rivals.is_some_and(|rivals| rivals.start.searches_in_order());
        let ends = self.line_ends(id).into_iter();
        let mut all: Vec<(f64, Place)> = ends
            .map(|(at, join, out)| {
                let shut = by_the_piece && self.is_at_a_town(at);
                let ways = if shut { Vec::new() } else { vec![out] };
                let cells = squared(distance(at, town) / CELL);
                (
                    cells * END_COUNTS[0] - END_COUNTS[1],
                    Place { at, join, ways },
                )
            })
            .collect();
        let places = self.station_places();
        let chain = places.iter().find(|place| place.station == id);
        let chain = chain.and_then(|place| self.chains().into_iter().nth(place.chain));
        let lines = chain.into_iter().flat_map(|chain| chain.lines);
        for path in lines.flat_map(|line| line.paths) {
            if self.network.station_of(path).is_some() {
                continue;
            }
            if by_the_piece {
                for at in self.pieces_to_leave(path) {
                    let contact = Contact::Path { path, segment: 0 };
                    if let Some((at, join)) = self.network.branch_at(contact, at) {
                        let ways = self.network.branch_ways(path, at).to_vec();
                        let cells = squared(distance(at, town) / CELL);
                        all.push((cells, Place { at, join, ways }));
                    }
                }
                continue;
            }
            let near = self.network.branch_nearest(once(path), town);
            let Some((at, join @ Join::Branch { path })) = near else {
                continue;
            };
            let ways = self.network.branch_ways(path, at).to_vec();
            all.push((squared(distance(at, town) / CELL), Place { at, join, ways }));
        }
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut taken: Vec<Place> = Vec::new();
        for (_, place) in all {
            let apart = |other: &Place| {
                [0, 1]
                    .iter()
                    .any(|&axis| (other.at[axis] - place.at[axis]).abs() > LEAVES_APART * CELL)
            };
            if taken.len() < LEAVES && taken.iter().all(apart) {
                taken.push(place);
            }
        }
        taken
    }

    /// Whether a free end lies so near a town that the original sends the line back from it,
    /// where it goes round in a circle and does not arrive (`0x00402cb0`).
    fn is_at_a_town(&self, end: WorldPoint) -> bool {
        (0..self.places.len()).any(|town| {
            let away = distance(self.places[town].at, end) / CELL;
            away < STUB_AT_AN_END * 9.4
                && away < STUB_AT_AN_END * stub_reach(self.houses_of(town).1)
        })
    }

    /// Whether a later line cannot end in a town because another company has a station with
    /// track there: the original goes on from that track and does not arrive (`0x004046a0`).
    /// Declared: never, where it might by luck.
    fn is_anothers(&self, town: usize) -> bool {
        let rivals = self.rivals.as_ref();
        let guest = self.guest.as_deref();
        let there = guest.and_then(|guest| guest.served.get(town));
        rivals.is_some_and(|rivals| rivals.start.searches_in_order())
            && there.is_some_and(|served| served.stations > 0)
    }

    /// The middles of the pieces of a path that a new line may leave from (`0x0048e3f0`):
    /// far enough from every town, and with no branch, bridge or tunnel in or beside them.
    fn pieces_to_leave(&self, path: usize) -> Vec<WorldPoint> {
        let network = &self.network;
        let points = &network.paths()[path];
        let ground = network.on_the_ground(path);
        let world = self.track_world();
        let ends = crate::bridge::vertex_distances(points);
        let whole = ends[ends.len() - 1];
        let all = network.paths().iter().zip(network.joins());
        let branches = all.flat_map(|(other, joins)| {
            let own = |join: &Option<Join>| *join == Some(Join::Branch { path });
            let first = other.first().filter(|_| own(&joins[0]));
            first
                .into_iter()
                .chain(other.last().filter(|_| own(&joins[1])))
        });
        let branches: Vec<WorldPoint> = branches.copied().collect();
        let sound = |along: f64| {
            let along = along.clamp(0.0, whole);
            let at = crate::bridge::point_at(points, &ends, along);
            let segment = ends
                .partition_point(|end| *end <= along)
                .clamp(1, ends.len() - 1)
                - 1;
            let stands = ground.as_ref().is_none_or(|ground| ground[segment]);
            stands && !world.is_water(at) && !world.is_river(at)
        };
        let count = (whole / PIECE) as usize;
        let middles = (0..count).map(|piece| (piece as f64 + 0.5) * PIECE);
        middles
            .filter(|along| [-PIECE, 0.0, PIECE].iter().all(|by| sound(along + by)))
            .map(|along| crate::bridge::point_at(points, &ends, along))
            .filter(|at| {
                let mut towns = self.places.iter();
                let free = towns.all(|town| distance(town.at, *at) >= CLEAR_OF_TOWNS * CELL);
                free && branches.iter().all(|one| distance(*one, *at) > 1.5 * PIECE)
            })
            .collect()
    }

    /// Plans a line as [`Session::try_a_line`] does, by the original's own way.
    pub(super) fn try_a_straight_line(
        &mut self,
        from: Option<usize>,
        towns: &[usize],
    ) -> Option<Planned> {
        let marker = |town: usize| self.places[town].at;
        let Some(id) = from else {
            let [a, b] = [*towns.first()?, *towns.get(1)?];
            let stubs = [self.stub_of(a, marker(b)), self.stub_of(b, marker(a))];
            return self.lay_between(Err(stubs[0]), stubs[1], towns);
        };
        let town = *towns.first()?;
        if self.is_anothers(town) {
            return None;
        }
        let leaves = self.leaves_for(id, marker(town));
        let (network, prints) = (self.network.clone(), self.live_site.footprints.len());
        let open = leaves.into_iter().filter(|place| !place.ways.is_empty());
        open.into_iter().find_map(|place| {
            let stub = self.stub_of(town, place.at);
            let line = self.lay_between(Ok(place), stub, towns);
            self.live_site.footprints.truncate(prints);
            self.network = network.clone();
            line
        })
    }

    /// A line from track that is there, or from a new town's stub, to a new town's.
    fn lay_between(
        &mut self,
        from: Result<Place, Stub>,
        to: Stub,
        towns: &[usize],
    ) -> Option<Planned> {
        let new: Vec<Stub> = from
            .as_ref()
            .err()
            .copied()
            .into_iter()
            .chain([to])
            .collect();
        let mut stations = Vec::with_capacity(new.len());
        let mut ends = Vec::with_capacity(new.len());
        for stub in &new {
            let (at, heading) = Session::stands_by(stub);
            if !self.place_takes_a_station(at, heading) {
                return None;
            }
            let id = self.next_station_id() + stations.len();
            self.live_site.footprints.push(Footprint {
                slot: id,
                building_type: STATION_TYPE.to_string(),
                provenance: Provenance::Declared,
                polygon: station_polygon_by(self.angles, at, heading),
            });
            self.network.record_station_by(self.angles, id, at, heading);
            stations.push((at, heading));
            let path = self.network.track_of(id)?;
            let free = self.network.free_ends(path).into_iter();
            let ahead = |end: &(WorldPoint, Join, WorldPoint)| {
                end.2[0] * stub.out[0] + end.2[1] * stub.out[1] > 0.5
            };
            let (at, join, _) = free.into_iter().find(ahead)?;
            ends.push((at, join));
        }
        let world = self.track_world_for(self.rivals_laying());
        let wet = |at: WorldPoint| !world.inside_map(at) || world.is_water(at);
        if new.iter().any(|stub| wet(stub.end) || wet(stub.start)) {
            return None;
        }
        let height = |at: WorldPoint| world.height(at);
        let last = (to.end, to.out);
        let first = match &from {
            Err(stub) => (stub.end, stub.out),
            Ok(place) => {
                // It leaves for the bend, and that lies by where it leaves.
                let near = place.toward(to.end);
                match straight::bend(self.angles, [near, last], &height, &wet) {
                    Some(Bend { at, .. }) => place.toward(at),
                    None => near,
                }
            }
        };
        let way = straight::way(self.angles, [first, last], &height, &wet)?;
        let mut points = way.points;
        let (mut joins, mut stub) = ([None, None], 0.0);
        joins[1] = ends.last().map(|(_, join)| *join);
        match &from {
            Err(_) => {
                points.insert(0, ends[0].0);
                joins[0] = Some(ends[0].1);
                stub = distance(ends[0].0, new[0].end);
            }
            Ok(place) => joins[0] = Some(place.join),
        }
        let far = path_length(&points);
        points.push(ends.last()?.0);
        super::ways::on_the_grid(&mut points);
        let path = BuildTrackPath { points, joins };
        let parts = Parts {
            stub,
            far,
            bend: way.bend.map(|(along, first)| (stub + along, first)),
        };
        // Each stub is laid towards its town, and both halves towards the bend.
        let length = path_length(&path.points);
        let mut laid = vec![(stub, 0.0), (far, length)];
        match parts.bend {
            Some((bend, _)) => laid.extend([(stub, bend), (far, bend)]),
            None => laid.push((stub, far)),
        }
        // In a game that knows no bridges nothing carries track over water.
        let bridged = world.bridge_year().is_some();
        if !bridged && piece_middles(&path.points).into_iter().any(wet) {
            return None;
        }
        let own = self.network.paths().iter().map(Vec::as_slice);
        let others = self.others().iter().flat_map(|one| &one.lines);
        let lines = Lines::new(own.chain(others.map(|line| line.points())));
        if lines.length_along(&path.points) > MOST_ON_TRACK
            || self.network.check_order(&path, &world).is_err()
            || straight::is_too_steep(&path.points, &laid, &world)
        {
            return None;
        }
        let laying = self.rivals_laying().used(&path.points, &self.track_world());
        self.priced(towns, stations, path, laying, parts)
    }

    /// The price of the track that lies under a new station.
    pub(super) fn own_track(&self, (at, heading): (WorldPoint, f64)) -> f64 {
        self.track_cost(&station_track_by(self.angles, at, heading))
    }
}
