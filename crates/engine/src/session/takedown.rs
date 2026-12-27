//! Taking down track and stations (#425, `docs/evidence/taking-down-v1.md`): what refuses
//! it, what it costs and takes off the books, and what becomes of the trains.
//!
//! The rules are the original's (`0x0044b160`), as far as its code was read: a piece of
//! track costs [`A_PIECE`] and a station or a service building [`A_BUILDING`] to take
//! down, nothing is paid back, and what was paid for them is written off. A bridge or a
//! tunnel goes as a whole. Track within two pieces of a station or of a train stays.

use std::collections::{BTreeMap, BTreeSet};

use rt3_kit::companies::Line;

use super::{SessionOrder, *};
use crate::standing::Service;
use crate::track::{BuildKind, Pieces, Stretch};

/// Dollars to take down a piece of track (`0x005ca06c`).
pub const A_PIECE: f64 = 500.0;
/// Dollars to take down a station, a service tower or a maintenance shed (`0x005c85b0`).
pub const A_BUILDING: f64 = 5_000.0;
/// Track so many pieces from a station or a train stays (`0x0041c010`, `0x0047f250`).
const NEAR: usize = 2;

/// Something of the company's to take down.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TakeDown {
    Track(Vec<Stretch>),
    /// A station, by its id. Its track stays, but for track of its own that nothing joins.
    Station(usize),
    /// A service tower or a maintenance shed, by its place among the buildings of the
    /// railway the game began with.
    Service(usize),
    /// A building that nobody owns, by its number among those of the map.
    Building(usize),
}

impl TakeDown {
    pub fn order(self) -> SessionOrder {
        match self {
            TakeDown::Track(stretches) => SessionOrder::TakeDownTrack { stretches },
            TakeDown::Station(station) => SessionOrder::TakeDownStation { station },
            TakeDown::Service(building) => SessionOrder::TakeDownService { building },
            TakeDown::Building(building) => SessionOrder::TakeDownBuilding { building },
        }
    }
}

/// Why something was not taken down, in the order the session checks.
#[derive(Debug, Clone, PartialEq)]
pub enum TakeDownRefusal {
    /// The scenario forbids to take anything down.
    Barred,
    /// The order names no track.
    NothingNamed,
    /// It names a piece the company does not have.
    UnknownTrack,
    UnknownStation {
        station: usize,
    },
    UnknownService {
        building: usize,
    },
    /// No such building stands, or the game does not have buildings in the way.
    UnknownBuilding {
        building: usize,
    },
    /// A company owns it.
    BuildingOwned {
        building: usize,
        name: String,
    },
    /// A station stands at the track, or within two pieces of it. It has to go first.
    StationThere {
        station: usize,
        label: String,
    },
    /// The same of a service tower or a maintenance shed.
    ServiceThere {
        building: usize,
        name: String,
    },
    /// A train is on the track or within two pieces of it.
    TrainOnTrack {
        train: usize,
    },
    TooExpensive(Shortfall),
}

impl TakeDownRefusal {
    /// The reason's name, as the message area shows it.
    pub fn name(&self) -> &'static str {
        match self {
            TakeDownRefusal::Barred => "TakeDownBarred",
            TakeDownRefusal::NothingNamed => "NothingToTakeDown",
            TakeDownRefusal::UnknownTrack => "UnknownTrack",
            TakeDownRefusal::UnknownStation { .. } => "UnknownStation",
            TakeDownRefusal::UnknownService { .. } => "UnknownService",
            TakeDownRefusal::UnknownBuilding { .. } => "UnknownBuilding",
            TakeDownRefusal::BuildingOwned { .. } => "BuildingOwned",
            TakeDownRefusal::StationThere { .. } => "StationThere",
            TakeDownRefusal::ServiceThere { .. } => "ServiceThere",
            TakeDownRefusal::TrainOnTrack { .. } => "TrainOnTrack",
            TakeDownRefusal::TooExpensive(_) => "TakeDownTooExpensive",
        }
    }
}

/// What becomes of a train when track or a station goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fate {
    /// It runs on as before.
    RunsOn,
    /// It goes to the first of the stops that are left, another way or from the start,
    /// and what it carries is lost.
    StartsAgain,
    /// No track joins its stops any more, or fewer than two are left: it keeps what it is
    /// and waits for others. What it carries is lost.
    Waits,
}

/// What taking something down comes to.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TakenDown {
    /// The pieces of track that go, whole bridges among them.
    pub track: Vec<Stretch>,
    pub pieces: usize,
    /// What it costs, and what leaves the books without being paid back.
    pub cost: f64,
    pub written_off: f64,
    /// What the railway costs to keep in a year, before and after.
    pub upkeep: [f64; 2],
    /// Its miles of track as the original counts them, before and after.
    pub miles: [usize; 2],
    /// The trains that do not just run on.
    pub trains: Vec<(usize, Fate)>,
    /// The towns that have no line to another town any more.
    pub towns: Vec<String>,
    /// How many of the map's territories are joined, before and after, in a game that has
    /// them.
    pub territories: Option<[usize; 2]>,
}

/// What each thing of the company's railway stands at in its books, and the part of that it
/// costs to keep in a year.
#[derive(Debug, Clone, Default)]
pub struct Worth {
    /// By the numbers of the pieces of track.
    pub pieces: Vec<f64>,
    pub stations: BTreeMap<usize, f64>,
    /// By their place among the buildings of the railway the game began with.
    pub services: BTreeMap<usize, f64>,
    /// Of track, and of stations and service buildings.
    pub kept_for: [f64; 2],
}

/// What the company's railway stands at in the books since something was taken down: all
/// that was there then, which no undo takes back.
#[derive(Debug, Clone, Default)]
pub(super) struct Kept {
    /// What was paid for each path of the network there was then.
    track: Vec<f64>,
    /// And for each station and service building.
    stations: BTreeMap<usize, f64>,
    services: BTreeMap<usize, f64>,
    /// The service buildings that were taken down.
    gone: BTreeSet<usize>,
    /// No station gets an id that another had.
    next_station: usize,
}

impl Kept {
    pub fn next_station(&self) -> usize {
        self.next_station
    }

    pub fn has(&self, station: usize) -> bool {
        self.stations.contains_key(&station)
    }

    /// The books of a part of the railway: what each path of it was paid for, the stations
    /// that `has` holds for and the service buildings that `serves` does, of `buildings` in
    /// the list. The rest are gone from it.
    pub fn parted(
        &self,
        track: Vec<f64>,
        has: impl Fn(usize) -> bool,
        serves: impl Fn(usize) -> bool,
        buildings: usize,
    ) -> Kept {
        let of = |all: &BTreeMap<usize, f64>, stays: &dyn Fn(usize) -> bool| {
            let all = all.iter().filter(|(id, _)| stays(**id));
            all.map(|(id, paid)| (*id, *paid)).collect()
        };
        let gone = (0..buildings).filter(|one| self.gone.contains(one) || !serves(*one));
        Kept {
            track,
            stations: of(&self.stations, &has),
            services: of(&self.services, &serves),
            gone: gone.collect(),
            next_station: self.next_station,
        }
    }

    /// The books of two railways in one. `from` says of each path whose it was and its
    /// number there; the other's service buildings come `shift` places later in the list,
    /// and all of theirs stands at a `part` of what it did.
    pub fn with(mut self, other: Kept, from: &[(usize, usize)], shift: usize, part: f64) -> Kept {
        let track = from.iter().map(|(whose, path)| match whose {
            0 => self.track[*path],
            _ => other.track[*path] * part,
        });
        self.track = track.collect();
        let stations = other.stations.into_iter();
        self.stations
            .extend(stations.map(|(id, paid)| (id, paid * part)));
        let services = other.services.into_iter();
        self.services
            .extend(services.map(|(index, paid)| (index + shift, paid * part)));
        self.gone
            .extend(other.gone.into_iter().map(|index| index + shift));
        self
    }
}

/// Shares a sum by weights. By their number where they weigh nothing.
fn shared(sum: f64, weights: &[f64]) -> Vec<f64> {
    let all: f64 = weights.iter().sum();
    let count = weights.len() as f64;
    let share = |weight: &f64| match all > 0.0 {
        true => sum * weight / all,
        false => sum / count,
    };
    weights.iter().map(share).collect()
}

impl Session {
    /// The pieces of the company's track, for what is taken down. They are found anew
    /// after each order that changes it.
    pub fn pieces(&self) -> Pieces {
        self.network.pieces()
    }

    /// The pieces that stay because a station or a service building stands within two of
    /// them, with which one.
    pub fn pieces_held(&self, pieces: &Pieces) -> BTreeMap<usize, TakeDown> {
        let mut held = BTreeMap::new();
        for station in &self.stations {
            let at = self.network.pieces_at_station(pieces, station.id);
            for piece in pieces.within(&at, NEAR) {
                held.entry(piece).or_insert(TakeDown::Station(station.id));
            }
        }
        let own = self.own_standing();
        for building in self.services() {
            let place = own.and_then(|own| own.buildings[building].on);
            let Some((_, at)) = place else {
                continue;
            };
            let on = pieces.nearest(at, |_| true);
            let Some((piece, _)) = on.filter(|(_, away)| *away < 1.0) else {
                continue;
            };
            let path = pieces.place(piece).0;
            let at = self.network.pieces_at(pieces, path, at);
            for piece in pieces.within(&at, NEAR) {
                held.entry(piece).or_insert(TakeDown::Service(building));
            }
        }
        held
    }

    /// The pieces on the way of any train, there and back.
    pub fn pieces_in_use(&self, pieces: &Pieces) -> BTreeSet<usize> {
        let trains = self.trains();
        let ways = trains.iter().filter_map(|train| train.route);
        pieces.on_ways(ways.map(|(path, _)| path.points.as_slice()))
    }

    /// Whether a piece is of the railway that stood as the game began.
    pub fn piece_stood(&self, pieces: &Pieces, piece: usize) -> bool {
        self.network.standing_line(pieces.place(piece).0).is_some()
    }

    /// The service towers and maintenance sheds the company still has, by their place
    /// among the buildings of the railway the game began with.
    pub fn services(&self) -> Vec<usize> {
        let buildings = self.own_standing().map_or(&[][..], |own| &own.buildings);
        let gone = self.kept.as_ref().map(|kept| &kept.gone);
        let stands = |index: &usize| gone.is_none_or(|gone| !gone.contains(index));
        let serve = |index: &usize| !matches!(buildings[*index].service, Service::Station(_));
        (0..buildings.len()).filter(serve).filter(stands).collect()
    }

    /// `chosen` with the whole of each bridge and tunnel that any of it is on.
    pub fn with_whole_bridges(&self, pieces: &Pieces, chosen: &BTreeSet<usize>) -> BTreeSet<usize> {
        self.network
            .with_structures(pieces, chosen, &self.track_world())
    }

    /// The train that is on some pieces or within two of them.
    pub(super) fn train_at(&self, pieces: &Pieces, chosen: &BTreeSet<usize>) -> Option<usize> {
        let near = pieces.within(chosen, NEAR);
        let mut trains = self.trains().into_iter();
        let there = trains.find(|train| {
            train
                .drawn
                .is_some_and(|trip| !pieces.under(&line_under(trip)).is_disjoint(&near))
        });
        there.map(|train| train.id)
    }

    /// Checks an order that takes something down as [`Session::apply`] would, without
    /// applying it: what it comes to. The order is tried on a copy.
    pub fn check_take_down(&self, what: &TakeDown) -> Result<TakenDown, TakeDownRefusal> {
        // What it leads to takes a copy; what refuses it does not.
        self.may_take_down(what)?;
        self.clone().take_down(what)
    }

    /// What goes, and what it costs, if nothing refuses it.
    pub fn may_take_down(
        &self,
        what: &TakeDown,
    ) -> Result<(BTreeSet<usize>, f64), TakeDownRefusal> {
        // The map says so beside the deals it bars, and so in games with those alone.
        if self.bars().is_some_and(|bars| bars.bulldozer) {
            return Err(TakeDownRefusal::Barred);
        }
        let price = |each: f64, count: usize| match self.prices {
            Some(_) => each * count as f64,
            None => 0.0,
        };
        let (gone, cost) = match what {
            TakeDown::Track(stretches) => {
                if stretches.is_empty() {
                    return Err(TakeDownRefusal::NothingNamed);
                }
                let pieces = self.pieces();
                let named = pieces.of(stretches);
                let named = named.ok_or(TakeDownRefusal::UnknownTrack)?;
                let gone = self.with_whole_bridges(&pieces, &named);
                let held = self.pieces_held(&pieces);
                let there = gone.iter().find_map(|piece| held.get(piece));
                if let Some(there) = there {
                    return Err(self.stands_there(there));
                }
                if let Some(train) = self.train_at(&pieces, &gone) {
                    return Err(TakeDownRefusal::TrainOnTrack { train });
                }
                let cost = price(A_PIECE, gone.len());
                (gone, cost)
            }
            TakeDown::Station(station) => {
                let station = *station;
                if !self.stations.iter().any(|one| one.id == station) {
                    return Err(TakeDownRefusal::UnknownStation { station });
                }
                // Track of its own that nothing joins goes with it.
                let own = self.network.track_of(station);
                let own = own.filter(|path| !self.network.is_joined(*path));
                let gone = own.map_or_else(BTreeSet::new, |path| {
                    let pieces = self.pieces();
                    let all = 0..pieces.on(path);
                    all.map(|piece| pieces.number(path, piece)).collect()
                });
                (gone, price(A_BUILDING, 1))
            }
            TakeDown::Service(building) => {
                let building = *building;
                if !self.services().contains(&building) {
                    return Err(TakeDownRefusal::UnknownService { building });
                }
                (BTreeSet::new(), price(A_BUILDING, 1))
            }
            TakeDown::Building(building) => {
                let asked = self.building_price(*building)?;
                (BTreeSet::new(), price(asked, 1))
            }
        };
        if cost > 0.0 {
            afford(cost, self.player.cash).map_err(TakeDownRefusal::TooExpensive)?;
        }
        Ok((gone, cost))
    }

    fn stands_there(&self, what: &TakeDown) -> TakeDownRefusal {
        let own = self.own_standing();
        match what {
            TakeDown::Service(building) => TakeDownRefusal::ServiceThere {
                building: *building,
                name: own.map_or_else(String::new, |own| own.buildings[*building].name.clone()),
            },
            TakeDown::Station(id) => {
                let mut stations = self.stations.iter();
                let label = stations.find(|one| one.id == *id);
                TakeDownRefusal::StationThere {
                    station: *id,
                    label: label.map_or_else(String::new, |one| one.label.clone()),
                }
            }
            TakeDown::Track(_) | TakeDown::Building(_) => TakeDownRefusal::UnknownTrack,
        }
    }

    /// Takes it down.
    pub(super) fn take_down(&mut self, what: &TakeDown) -> Result<TakenDown, TakeDownRefusal> {
        let (gone, cost) = self.may_take_down(what)?;
        Ok(self.lose(what, gone, cost))
    }

    /// Takes something off the map that nothing keeps, for so much.
    pub(super) fn lose(&mut self, what: &TakeDown, gone: BTreeSet<usize>, cost: f64) -> TakenDown {
        let before = (self.yearly_upkeep(), self.track_pieces(None) / 2);
        let (towns, territories) = (self.connected_cities(), self.territories_connected());
        let assets = self.assets();
        let mut kept = self.settle_books();
        let mut taken = TakenDown {
            cost,
            ..TakenDown::default()
        };
        let mut closed = None;
        match what {
            TakeDown::Track(_) => {}
            TakeDown::Building(building) => self.clear_building(*building),
            TakeDown::Service(building) => {
                kept.services.remove(building);
                kept.gone.insert(*building);
                let slot = self.own_standing().map(|own| own.buildings[*building].slot);
                let prints = &mut self.live_site.footprints;
                prints.retain(|print| Some(print.slot) != slot);
            }
            TakeDown::Station(station) => {
                kept.stations.remove(station);
                closed = Some(*station);
            }
        }
        if !gone.is_empty() {
            let pieces = self.pieces();
            taken.pieces = gone.len();
            taken.track = pieces.stretches(&gone);
            let cut = self.network.without_pieces(&pieces, &gone);
            kept.track = self.paid_on(&pieces, &cut.from, &kept);
            self.network = cut.network;
        }
        if let Some(station) = closed {
            self.network = self.network.without_station(station);
            self.stations.retain(|built| built.id != station);
            let site = &mut self.live_site;
            site.footprints.retain(|print| print.slot != station);
            site.stations.retain(|target| {
                !matches!(target.kind, TargetKind::StationPoint { station: id, .. } if id == station)
            });
            if let Some(carriage) = &mut self.carriage {
                carriage.shut_station(self.tick, station);
            }
            self.forget_station(station);
        }
        if gone.is_empty() && closed.is_none() {
            // The track is as it was, and what was built on it is here to stay.
            let nothing = BTreeSet::new();
            self.network = self
                .network
                .without_pieces(&self.pieces(), &nothing)
                .network;
        }
        self.kept = Some(Box::new(kept));
        self.cleared.clear();
        let after = self.assets();
        let track = assets.track - after.track;
        let stations = assets.stations - after.stations;
        self.player.cash -= cost;
        // The loss is a cost of the year that takes no cash: of track with the
        // miscellaneous ones, of a station with its upkeep (`0x00490bf0`, `0x0040e1f2`).
        self.player.costs += cost + track + stations;
        self.note_line(Line::MiscCosts, -(cost + track));
        self.note_line(Line::StationMaintenance, -stations);
        taken.written_off = track + stations;
        taken.trains = self.trains_go_on(closed);
        self.count_track();
        taken.upkeep = [before.0, self.yearly_upkeep()];
        taken.miles = [before.1, self.track_pieces(None) / 2];
        let still = self.connected_cities();
        taken.towns = towns.into_iter().filter(|t| !still.contains(t)).collect();
        taken.territories = territories
            .zip(self.territories_connected())
            .map(Into::into);
        taken
    }

    /// What was paid for each stretch that is left of the network's paths.
    pub(super) fn paid_on(&self, pieces: &Pieces, from: &[Stretch], kept: &Kept) -> Vec<f64> {
        let worth = |path: usize| self.paid_by_piece(pieces, path, kept.track[path]);
        let mut known: BTreeMap<usize, Vec<f64>> = BTreeMap::new();
        let track = from.iter().map(|one| {
            if one.from == 0 && one.to + 1 == pieces.on(one.path) {
                return kept.track[one.path];
            }
            let paid = known.entry(one.path).or_insert_with(|| worth(one.path));
            paid[one.from..=one.to].iter().sum()
        });
        track.collect()
    }

    /// What was paid for each piece of a path that cost so much as a whole.
    fn paid_by_piece(&self, pieces: &Pieces, path: usize, whole: f64) -> Vec<f64> {
        let paid = match self.network.standing_line(path) {
            Some(line) => line.paid(),
            None => self.network.dearness(path, pieces, &self.track_world()),
        };
        shared(whole, &paid)
    }

    /// What everything of the railway stands at in the books, piece by piece, and what it
    /// costs to keep. Nothing in a sandbox.
    pub fn worth_by_piece(&self, pieces: &Pieces) -> Worth {
        let kept = self.settle_books();
        let track = kept.track.iter().enumerate();
        let track = track.flat_map(|(path, whole)| {
            let first = self.paid_by_piece(pieces, path, *whole).into_iter();
            let seconds = self.network.paid_for_seconds(path, pieces);
            first.zip(seconds).map(|(first, second)| first + second)
        });
        let part = self
            .prices
            .as_ref()
            .map_or(0.0, |prices| prices.upkeep_per_year);
        Worth {
            pieces: track.collect(),
            stations: kept.stations,
            services: kept.services,
            kept_for: ["track-maintenance", "station-maintenance"]
                .map(|key| self.dearness(key) * self.kept_at() * part),
        }
    }

    /// What everything that stands now was paid for, one by one. An undo no longer
    /// reaches it.
    pub(super) fn settle_books(&self) -> Kept {
        let mut kept = match &self.kept {
            Some(kept) => (**kept).clone(),
            None => self.kept_at_the_start(),
        };
        kept.next_station = self.next_station_id();
        let mut builds = self.cleared.iter().map(|build| build.paid);
        for track in self.network.build_kinds() {
            let paid = builds.next().unwrap_or(0.0);
            match track {
                // A station's price is the station's, with the track it brings along.
                BuildKind::Path => kept.track.push(paid),
                // The network has it piece by piece.
                BuildKind::Second => {}
                BuildKind::OwnTrack => kept.track.push(0.0),
                BuildKind::Stand => {}
                BuildKind::Service(building) => {
                    kept.services.insert(building, paid);
                }
            }
        }
        let usual = self.prices.as_ref().map_or(0.0, |prices| prices.station);
        for station in &self.stations {
            if !kept.has(station.id) && !self.stood(station.id) {
                let paid = self.station_paid(station.id, usual);
                kept.stations.insert(station.id, paid);
            }
        }
        kept
    }

    fn kept_at_the_start(&self) -> Kept {
        let mut kept = Kept::default();
        let Some(own) = self.own_standing() else {
            return kept;
        };
        let lines: Vec<f64> = (own.lines.iter())
            .map(|line| line.paid().iter().sum())
            .collect();
        if !lines.is_empty() {
            kept.track = shared(self.valued(own.track_value), &lines);
        }
        let paid: Vec<f64> = (0..own.buildings.len())
            .map(|index| own.building_paid.get(index).copied().unwrap_or(0.0))
            .collect();
        // A station without track is not taken over, and stays in the books all the same.
        let values = shared(self.valued(own.station_value), &paid);
        let mut stations = 0;
        for (index, (one, paid)) in own.buildings.iter().zip(values).enumerate() {
            if matches!(one.service, Service::Station(_)) && one.on.is_some() {
                kept.stations.insert(self.first_station() + stations, paid);
                stations += 1;
            } else {
                kept.services.insert(index, paid);
            }
        }
        kept
    }

    /// A value of the books: none in a sandbox.
    fn valued(&self, value: f64) -> f64 {
        self.prices.as_ref().map_or(0.0, |_| value)
    }

    /// What the railway the game began with, and what no undo takes back, stands at in the
    /// books: its track and its stations.
    pub(super) fn settled(&self) -> [f64; 2] {
        if let Some(kept) = &self.kept {
            let services: f64 = kept.services.values().sum();
            let stations: f64 = kept.stations.values().sum();
            let track = kept.track.iter().sum::<f64>() + self.network.settled_seconds();
            return [track, stations + services];
        }
        let own = self.own_standing();
        own.map_or([0.0; 2], |own| [own.track_value, own.station_value])
    }

    /// Whether a station is among those of [`Session::settled`].
    pub(super) fn is_settled(&self, station: usize) -> bool {
        match &self.kept {
            Some(kept) => kept.has(station),
            None => self.stood(station),
        }
    }
}

/// The ground under a train: from its last car to its head.
pub(super) fn line_under(trip: &Train) -> Vec<WorldPoint> {
    let path = &trip.movement.path;
    let head = trip.movement.distance;
    let long = VEHICLE_SPACE * (1 + trip.consist.car_count()) as f64;
    let back = (head - long).max(0.0);
    let at = |along: f64| {
        let points: Vec<WorldPoint> = path.points.iter().map(|[x, z, _]| [*x, *z]).collect();
        crate::bridge::point_at(&points, &path.cumulative, along)
    };
    let inner = path.points.iter().zip(&path.cumulative);
    let inner = inner.filter(|(_, along)| **along > back && **along < head);
    let mut line = vec![at(back)];
    line.extend(inner.map(|([x, z, _], _)| [*x, *z]));
    line.push(at(head));
    line
}
