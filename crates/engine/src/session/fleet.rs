//! The player's trains, in a game with several (#383,
//! `docs/evidence/several-trains-v1.md`): each has its own stops, cargo and
//! earnings, and runs on while others are bought, sent elsewhere or retired and
//! while track is built.
//!
//! **Meeting.** The original keeps the train that holds each piece of track.
//! A train whose head comes to a piece another holds is weighed against it, and
//! the lighter stops where it is, holds nothing and waits until the track under
//! it is clear, while the other runs through (`0x004afeb0`, `0x004b2580`). A
//! train that stands at a station holds nothing either. So no two trains ever
//! wait for each other. The engine does the same with the stretches of line
//! under the trains in place of pieces.

use std::cell::{OnceCell, RefCell};

use super::famous::Mean;
use super::overview::{Passed, YEARS_OF_TRAINS};
use super::pull::{Pulled, Rule};
use super::quick::{HashMap, HashSet};
use super::*;
use crate::carriage::{ExtraCars, Extras, MostCars, MOST_CARS};
use crate::pull::{Haul, BRAKED_OVER, BRAKES_OVER};
use crate::rng::SplitMix64;
use crate::services::Supply;
use crate::track::Roads;

/// The version of these rules a new game is started with: 2 since a train that
/// stands at a stop keeps its place when its way is found again (#387), 3 since a train is
/// billed by the week and one that was put at a stop has nothing to unload, 4 since it brakes
/// over three pieces of track and not five (#567), 5 since one that is sent elsewhere on its
/// way weighs what it has left (#634), 6 since one stands at a stop no longer than its work
/// takes there, 7 since one that is taken over as the game begins keeps its goods and stands
/// at the stop it stands at, 8 since one that comes in empty takes no time to unload, and one
/// that is low stands at a tower as it comes onto its piece of track, 9 since one can be
/// told how many cars it leaves a stop with at the least, 10 since a build does not set one back
/// that is where two points of the track lie on one place, 11 since one that beats its company's
/// record of speed is famous ([`super::famous`]).
pub const TRAINS_VERSION: u32 = 11;
/// The first version with famous trains.
const SETS_RECORDS: u32 = 11;
/// The first version with both of the third.
const BY_THE_WEEK: u32 = 3;
/// The first version with the shorter way to brake over.
const BRAKES_LATE: u32 = 4;
/// The first version that weighs a train again as it is sent elsewhere. Before, a new one that
/// had not left a stop had no weight at all, and went at a tenth of its speed.
const WEIGHED_AGAIN: u32 = 5;
/// Since this one a train's way is found again over every point of a place ([`Ground::twins`]).
const OVER_TWINS: u32 = 10;
/// Since this one a train stands at a stop no longer than its work takes there
/// ([`Session::stand`]).
const NO_LONGER: u32 = 6;
/// Since this one a train that is taken over keeps its goods and its place at a stop.
pub const KEEPS_ITS_GOODS: u32 = 7;
/// Since this one a train that put nothing down takes no time for it (`0x004ae0cc`), and
/// one that comes to a tower or a shed for what it lacks stands before the middle of its piece.
const EMPTIES_GO_ON: u32 = 8;
/// Since this one a train can be told to wait for cars (`SessionOrder::WaitForCars`).
const WAITS_FOR_CARS: u32 = 9;

/// How far two sums of the same lengths of track can lie apart.
const SAME_PLACE: f64 = 1e-6;
/// How far two sums of the same lengths of a line can lie apart.
const SAME_LENGTH: f64 = 1e-3;

/// Declared: the line a locomotive or a car takes up with its coupling, in
/// world units.
pub const VEHICLE_SPACE: f64 = 28.0;

/// Cargoes whose worth differs by no more than this count as equal, in dollars,
/// and the faster train goes first (`0x005c87f8`).
const LIKE_WORTH: f64 = 1_000.0;

/// Weeks of a year of twelve months of 28 days.
const WEEKS_A_YEAR: f64 = 48.0;

/// Declared: the steps of a tick in which trains are watched for a meeting, so
/// that one stops a few units from the other.
const SLICES: u32 = 16;

/// Why a `ChooseCargo` order was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CargoRefusal {
    /// In this game trains carry goods alone, whatever gains most.
    GoodsAlone,
    UnknownTrain {
        train: usize,
    },
    /// The train does not stop at the station.
    NoStop {
        station: usize,
    },
    /// The list of cargoes is empty.
    NothingNamed,
    /// More cars are chosen than a train has places for.
    TooManyCars,
    /// The map does not trade a cargo now.
    NotTraded {
        cargo: String,
    },
    /// In this game trains leave with what they have.
    NoWaiting,
    /// The train is to wait for more cars than it takes.
    TooFewCars {
        cars: usize,
    },
}

/// How many cars a train leaves its stops with at the least, and single stations. None at
/// first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LeastCars {
    pub all: usize,
    pub at: BTreeMap<usize, usize>,
}

impl LeastCars {
    /// How many it waits for at a station.
    pub fn at(&self, station: usize) -> usize {
        self.at.get(&station).copied().unwrap_or(self.all)
    }
}

impl CargoRefusal {
    /// The variant's name, as the log and the client show it.
    pub fn name(&self) -> &'static str {
        match self {
            CargoRefusal::GoodsAlone => "GoodsAlone",
            CargoRefusal::UnknownTrain { .. } => "UnknownTrain",
            CargoRefusal::NoStop { .. } => "NoStop",
            CargoRefusal::NothingNamed => "NothingNamed",
            CargoRefusal::TooManyCars => "TooManyCars",
            CargoRefusal::NotTraded { .. } => "NotTraded",
            CargoRefusal::NoWaiting => "NoWaiting",
            CargoRefusal::TooFewCars { .. } => "TooFewCars",
        }
    }
}

/// The track trains run on: the saved chain and what the orders built.
pub(super) struct Rails<'a> {
    pub chain: &'a [(usize, WorldPoint)],
    pub network: &'a Network,
    pub attachments: &'a [StationAttachment],
    pub stations: &'a [BuiltStation],
}

/// A way through a list of stops.
#[derive(Debug, Clone)]
pub(super) struct Route {
    pub way: (Path, Schedule),
    /// Each stop's place among the path's points.
    offsets: Vec<usize>,
}

impl Rails<'_> {
    pub fn chains(&self) -> Vec<Chain> {
        self.network.chains(self.chain)
    }

    /// Where each station is on the chains: a saved station at its piece,
    /// a station a committed path joined at that end. The first place wins
    /// if a station has two.
    pub fn places(&self, chains: &[Chain]) -> Vec<StationPlace> {
        let find = |point: ChainPoint| {
            chains
                .iter()
                .enumerate()
                .find_map(|(chain, found)| found.position(point).map(|index| (chain, index)))
        };
        let mut places: Vec<StationPlace> = Vec::new();
        let mut push = |station: usize, found: Option<(usize, usize)>| {
            if let Some((chain, point)) = found {
                if places.iter().all(|place| place.station != station) {
                    places.push(StationPlace {
                        station,
                        chain,
                        point,
                    });
                }
            }
        };
        for attachment in self.attachments {
            push(
                attachment.slot,
                find(ChainPoint::Saved {
                    piece: attachment.piece,
                }),
            );
        }
        for (path, points) in self.network.paths().iter().enumerate() {
            for (end, join) in self.network.joins()[path].iter().enumerate() {
                if let Some(Join::Station { station, .. }) = join {
                    let vertex = if end == 0 { 0 } else { points.len() - 1 };
                    push(*station, find(ChainPoint::Built { path, vertex }));
                }
            }
        }
        // A trackside station stands on its own track. It is on a chain in
        // the sense of the trains once other track continues that.
        for station in self.stations {
            if let Some(path) = self.network.track_of(station.id) {
                if self.network.is_continued(path) {
                    push(station.id, find(ChainPoint::Built { path, vertex: 1 }));
                }
            }
            if let Some((path, vertex)) = self.network.stand_of(station.id) {
                push(station.id, find(ChainPoint::Built { path, vertex }));
            }
        }
        places
    }

    /// Whether a station of the one kind hangs together by track with another
    /// one, of the other kind.
    pub fn joined(
        &self,
        from: impl Fn(&BuiltStation) -> bool,
        to: impl Fn(&BuiltStation) -> bool,
    ) -> bool {
        let places = self.places(&self.chains());
        let chains = |of: &dyn Fn(&BuiltStation) -> bool| -> Vec<(usize, usize)> {
            self.stations
                .iter()
                .filter(|station| of(station))
                .filter_map(|station| {
                    let place = places.iter().find(|place| place.station == station.id)?;
                    Some((station.id, place.chain))
                })
                .collect()
        };
        let to = chains(&to);
        chains(&from)
            .iter()
            .any(|(a, chain)| to.iter().any(|(b, other)| a != b && chain == other))
    }

    /// The cities that have a station that hangs together by track with one that serves
    /// another city and not this one, in the map's order (`0x00422850`).
    pub fn connected(&self, cities: &[Place]) -> Vec<String> {
        let places = self.places(&self.chains());
        let on_track: Vec<(usize, &BuiltStation)> = self
            .stations
            .iter()
            .filter_map(|station| {
                let place = places.iter().find(|place| place.station == station.id)?;
                (!station.serves.is_empty()).then_some((place.chain, station))
            })
            .collect();
        let joined = |city: &String| {
            on_track.iter().any(|(chain, station)| {
                station.serves.contains(city)
                    && on_track
                        .iter()
                        .any(|(other, far)| chain == other && !far.serves.contains(city))
            })
        };
        let cities = cities.iter().map(|place| &place.name);
        cities.filter(|city| joined(city)).cloned().collect()
    }

    /// The way through `stops` in order, each leg the shortest, or why there is
    /// none: the refusals of an `AssignSchedule` in the session's order.
    pub fn route(&self, stops: &[usize], dwell_ticks: u64) -> Result<Route, DispatchRefusal> {
        if stops.len() < 2 {
            return Err(DispatchRefusal::TooFewStops { count: stops.len() });
        }
        let chains = self.chains();
        let places = self.places(&chains);
        let way = |chain: usize, from, to| chains[chain].way(from, to);
        self.route_on((&chains, &places), &way, stops, dwell_ticks)
    }

    /// [`Rails::route`] over the chains and places already found.
    fn route_on(
        &self,
        (chains, station_places): (&[Chain], &[StationPlace]),
        way_of: &dyn Fn(usize, usize, usize) -> Option<Vec<usize>>,
        stops: &[usize],
        dwell_ticks: u64,
    ) -> Result<Route, DispatchRefusal> {
        if stops.len() < 2 {
            return Err(DispatchRefusal::TooFewStops { count: stops.len() });
        }
        // Every stop is looked up before the chains are compared, so a stop
        // on no chain is refused first wherever it is in the order.
        let places = stops
            .iter()
            .map(|&station| {
                station_places
                    .iter()
                    .find(|place| place.station == station)
                    .ok_or(DispatchRefusal::StopNotOnChain { station })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let chain_index = places[0].chain;
        if let Some(place) = places.iter().find(|place| place.chain != chain_index) {
            return Err(DispatchRefusal::StopsOnDifferentChains {
                station: place.station,
            });
        }
        let anchors: Vec<usize> = places.iter().map(|place| place.point).collect();
        if let Some(index) = anchors.windows(2).position(|pair| pair[0] == pair[1]) {
            return Err(DispatchRefusal::RepeatedStop { index: index + 1 });
        }
        let chain = &chains[chain_index];
        let way = |from, to| way_of(chain_index, from, to);
        let (segment, offsets) = route_path(chain, self.network.paths(), &anchors, &way);
        // Two points of the chain can share a 2D position (saved pieces
        // that differ only in the value the projection drops): a leg of
        // length 0 between consecutive stops.
        if let Some(index) = offsets
            .windows(2)
            .position(|pair| segment.cumulative[pair[1]] == segment.cumulative[pair[0]])
        {
            return Err(DispatchRefusal::RepeatedStop { index: index + 1 });
        }
        let terminal = offsets.len() - 1;
        let label = |slot: usize| {
            self.attachments
                .iter()
                .find(|attachment| attachment.slot == slot)
                .map(|found| found.label.clone())
                .or_else(|| {
                    self.stations
                        .iter()
                        .find(|station| station.id == slot)
                        .map(|station| station.label.clone())
                })
                .unwrap_or_else(|| format!("station {slot}"))
        };
        let schedule = Schedule::new(
            stops
                .iter()
                .zip(&offsets)
                .enumerate()
                .map(|(index, (&slot, &point))| Stop {
                    station: Station {
                        slot,
                        label: label(slot),
                    },
                    distance: segment.cumulative[point],
                    dwell_ticks: if index == terminal { 0 } else { dwell_ticks },
                })
                .collect(),
            segment.length(),
        )
        .expect("stops at increasing distances along the joined path");
        Ok(Route {
            way: (segment, schedule),
            offsets,
        })
    }
}

/// Who goes first where two trains meet, as the player says it (`+0xd8` of a train of the
/// original, `0x004abd70`), from the last to the first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Priority {
    /// It stands until it is told otherwise, and is in nobody's way.
    Stopped,
    Low,
    #[default]
    Normal,
    High,
}

impl Priority {
    pub const ALL: [Priority; 4] = [Self::Stopped, Self::Low, Self::Normal, Self::High];

    /// What a click on the original's button makes of it (`0x004bfa71`).
    pub fn next(self) -> Priority {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }

    /// The word an order and the digest have for it.
    pub fn word(self) -> &'static str {
        match self {
            Priority::Stopped => "stopped",
            Priority::Low => "low",
            Priority::Normal => "normal",
            Priority::High => "high",
        }
    }
}

/// Where a train may be in its work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// At a stop, off the running line.
    Standing,
    /// It holds the line under it.
    Running,
    /// Stopped on the line for another train to pass.
    Waiting,
    /// Stopped by the player: it holds nothing.
    Stopped,
}

/// One of the company's trains.
#[derive(Debug, Clone)]
pub(super) struct Owned {
    pub id: usize,
    pub consist: Consist,
    /// What was paid for it.
    paid: f64,
    /// Its stops as they were ordered, and how long it stands at each.
    stops: Option<(Vec<usize>, u64)>,
    /// The way through them and back to the first.
    route: Option<Route>,
    pub trip: Option<Train>,
    /// Where it stands while it waits for stops, as far as that is known. A view, not in the
    /// digest: it follows from the orders.
    stands: Option<WorldPoint>,
    /// What its locomotive makes of its cars and the line, in a game where they differ.
    pub pulled: Option<Pulled>,
    state: State,
    /// It was taken over between two stops, and no tick has said yet whether its line is free.
    /// A view, not in the digest.
    untried: bool,
    /// How far it came in the last tick. A view, not in the digest.
    moved: f64,
    aboard: Aboard,
    /// What it takes on.
    choices: CargoChoices,
    /// How many cars it waits for.
    least: LeastCars,
    priority: Priority,
    /// The ticks of its stand at a stop that go to its cars, after what came is put down. A
    /// view, not in the digest.
    loads_for: Option<u64>,
    /// What its last trip brought.
    last: Option<TripReceipt>,
    /// A reporting account rebuilt during replay, outside the state digest.
    pub(super) operating: TrainOperating,
    /// How far it came since its last stop, and over whose line.
    over: Over,
    /// What other companies had of what this trip has brought so far.
    given: f64,
    /// The profit of the year before, and of all years that are over. The same.
    pub(super) years: (Option<f64>, f64),
    /// The accounts of the years before this one, the last first. The same.
    past: Vec<TrainOperating>,
    /// Its mean speed in miles an hour, to which each month's end adds a tenth
    /// (`0x004a8ec0`), and the month it was last added to. The same.
    pace: (f64, u32),
    /// It leaves its first stop with a car or not at all: another company's by the rules
    /// of 1.06, since it was given stops there.
    waits: bool,
    /// The name that a record gave it: it is famous from then on, whoever has it.
    fame: Option<String>,
    /// Its mean speed since it came to a stop, in a game that knows records.
    mean: Mean,
}

/// The way of a train since its last stop (`0x004a6e70`): all of it, and what of it lay on
/// the lines of other companies, in the order it came on them.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Over {
    all: f64,
    theirs: Vec<(u32, f64)>,
}

/// So many owners get a share of what a trip brings.
const OWNERS: usize = 3;

impl Over {
    /// Adds the way between two distances along a path.
    fn add(&mut self, path: &Path, (from, to): (f64, f64), legs: &Legs) {
        self.all += to - from;
        let along = &path.cumulative;
        let first = along.partition_point(|at| *at <= from).saturating_sub(1);
        for leg in first..along.len().saturating_sub(1) {
            if along[leg] >= to {
                break;
            }
            let ends = in_order(key(&path.points[leg]), key(&path.points[leg + 1]));
            let Some(company) = legs.get(&ends) else {
                continue;
            };
            let way = to.min(along[leg + 1]) - from.max(along[leg]);
            let room = self.theirs.len() < OWNERS;
            match self.theirs.iter_mut().find(|(owner, _)| owner == company) {
                Some((_, had)) => *had += way,
                None if room => self.theirs.push((*company, way)),
                None => {}
            }
        }
    }

    /// Each owner's part of what the train is paid.
    pub fn parts(&self) -> impl Iterator<Item = (u32, f64)> + '_ {
        // Less than a unit is taken for one (`0x004abf44`).
        let all = self.all.max(1.0);
        let theirs = self.theirs.iter();
        theirs.map(move |(company, way)| (*company, way / all))
    }
}

/// The company's trains, in the order they were bought.
#[derive(Debug, Clone, Default)]
pub(super) struct Fleet {
    /// The rules the game was started with.
    version: u32,
    trains: Vec<Owned>,
    /// Where there is double track. It follows from the network.
    double: Double,
    /// What ran over the track. A view, not in the digest.
    passed: Passed,
    /// The stretches of other companies' lines its trains may run over, with whose they are.
    /// It follows from the networks.
    theirs: Legs,
    /// The company's record of speed in miles an hour, from its first tick on.
    record: Option<f64>,
    /// The records set in this game. A view, not in the digest.
    fames: Vec<Fame>,
}

/// Money credited and direct operating costs charged to a train this game year.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TrainOperating {
    pub revenue: f64,
    pub fuel: f64,
    pub upkeep: f64,
}

impl TrainOperating {
    pub fn profit(&self) -> f64 {
        self.revenue - self.fuel - self.upkeep
    }
}

/// What a train does at a stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Work {
    Unloading,
    Loading,
}

/// A train as a client shows it.
#[derive(Debug, Clone, Copy)]
pub struct TrainStatus<'a> {
    pub id: usize,
    pub consist: &'a Consist,
    /// The way it runs and its stops on it; `None` before it has any.
    pub route: Option<&'a (Path, Schedule)>,
    /// The trip under way.
    pub trip: Option<&'a Train>,
    /// Where to draw it: the trip under way, or the one that has just ended.
    pub drawn: Option<&'a Train>,
    /// How far it came in the last tick, along the way it is drawn on.
    pub moved: f64,
    /// Stopped for another train to pass.
    pub waiting: bool,
    /// It holds a record of speed: passengers pay a fifth more to board it.
    pub famous: bool,
    /// Who goes first, in a game where it can be told to.
    pub priority: Option<Priority>,
    /// It stands because the player stopped it.
    pub stopped: bool,
    /// What it does at the stop where it stands, as far as that is known.
    pub work: Option<Work>,
    /// What it takes on.
    pub choices: Option<&'a CargoChoices>,
    /// How many cars it waits for, in a game where it can be told to.
    pub least: Option<&'a LeastCars>,
    /// How many of its cars have something in them.
    pub loaded: usize,
    /// It stands at a stop with fewer of those than it leaves with.
    pub waits_for_cars: bool,
    /// What its last trip brought.
    pub last: Option<&'a TripReceipt>,
    /// The current year's operating account, where the fleet tracks it.
    pub operating: Option<TrainOperating>,
    /// Its profit of the last year, where it ran in one, and of all its years with this one.
    /// What it cost to buy is in neither.
    pub profits: Option<(Option<f64>, f64)>,
    /// The accounts of its years before this one, the last first.
    pub past: &'a [TrainOperating],
    /// Its mean speed in miles an hour, by the months' ends.
    pub mean_speed: Option<f64>,
    /// What it takes along of water, sand and oil and what has gone wrong with it, in a
    /// game where locomotives differ in pull.
    pub haul: Option<&'a Haul>,
}

/// The line a train takes up.
fn room(consist: &Consist) -> f64 {
    VEHICLE_SPACE * (1 + consist.car_count()) as f64
}

pub(super) type Key = [u64; 2];

pub(super) fn key(point: &[f64; 3]) -> Key {
    // Both zeros are one place.
    [0, 1].map(|axis| (point[axis] + 0.0).to_bits())
}

/// A part of one straight stretch of line, between two of its points in an
/// order that is the same from either side.
#[derive(Debug, Clone, Copy)]
pub(super) struct Span {
    ends: [Key; 2],
    from: f64,
    to: f64,
    /// On double track, whether it is the line of rails for trains that go from the first
    /// end to the second: each way has its own (`0x0048a620`).
    rails: Option<bool>,
}

/// Where the straight stretches of line have two tracks, by their ends in their order: from
/// where to where, from the first of them.
type Double = HashMap<[Key; 2], Vec<(f64, f64)>>;

/// Stretches of line by their ends in their order, with the company each is of.
pub(super) type Legs = HashMap<[Key; 2], u32>;

/// The stretches of `path` between two distances along it.
fn spans(path: &Path, from: f64, to: f64, double: &Double) -> Vec<Span> {
    let (from, to) = (from.max(0.0), to.min(path.length()));
    let along = &path.cumulative;
    let first = along.partition_point(|at| *at <= from).saturating_sub(1);
    let mut found = Vec::new();
    for leg in first..along.len().saturating_sub(1) {
        let (start, end) = (along[leg], along[leg + 1]);
        if start >= to {
            break;
        }
        let (low, high) = (from.max(start) - start, to.min(end) - start);
        if high <= low {
            continue;
        }
        let ends = [key(&path.points[leg]), key(&path.points[leg + 1])];
        let onward = ends[0] <= ends[1];
        let mut span = if onward {
            Span {
                ends,
                from: low,
                to: high,
                rails: None,
            }
        } else {
            let length = end - start;
            Span {
                ends: [ends[1], ends[0]],
                from: length - high,
                to: length - low,
                rails: None,
            }
        };
        let Some(two) = double.get(&span.ends) else {
            found.push(span);
            continue;
        };
        // In parts, each on one track or on two.
        let whole = span.to;
        let mut walked = span.from;
        for (low, high) in two {
            let (low, high) = (low.max(walked), high.min(whole));
            if low >= high {
                continue;
            }
            if low > walked {
                found.push(Span {
                    from: walked,
                    to: low,
                    ..span
                });
            }
            (span.from, span.to) = (low, high);
            found.push(Span {
                rails: Some(onward),
                ..span
            });
            walked = high;
        }
        if walked < whole {
            (span.from, span.to) = (walked, whole);
            found.push(span);
        }
    }
    found
}

impl Span {
    fn touches(&self, other: &Span) -> bool {
        self.ends == other.ends
            && self.rails == other.rails
            && self.from < other.to
            && other.from < self.to
    }
}

fn touch(a: &[Span], b: &[Span]) -> bool {
    a.iter().any(|a| b.iter().any(|b| a.touches(b)))
}

impl Owned {
    /// `waits` says whether it can be told to wait for cars.
    fn status(&self, waits: bool) -> TrainStatus<'_> {
        TrainStatus {
            id: self.id,
            consist: &self.consist,
            route: self.route.as_ref().map(|route| &route.way),
            trip: self.trip.as_ref(),
            drawn: self.trip.as_ref(),
            moved: self.moved,
            waiting: self.state == State::Waiting && !self.untried,
            famous: self.fame.is_some(),
            priority: Some(self.priority),
            stopped: self.state == State::Stopped,
            work: self.work(),
            choices: Some(&self.choices),
            least: waits.then_some(&self.least),
            loaded: self.aboard.car_count(),
            waits_for_cars: self.lacks_cars(),
            last: self.last.as_ref(),
            operating: Some(self.operating),
            profits: Some((self.years.0, self.years.1 + self.operating.profit())),
            past: &self.past,
            mean_speed: self.pulled.as_ref().map(|_| self.pace.0),
            haul: self.pulled.as_ref().map(|pulled| &pulled.haul),
        }
    }

    /// How many cars it has to have before it leaves the stop where it stands: what it was
    /// told, and one for another company's at its first (rule D of
    /// `docs/evidence/rules-106-v1.md`). `None` where it stands at no stop.
    fn leaves_with(&self) -> Option<usize> {
        let trip = self.trip.as_ref().filter(|trip| trip.dwelling())?;
        let (next, _) = trip.schedule_progress();
        let here = trip.schedule.stops.get(next.checked_sub(1)?)?;
        let most = self
            .choices
            .cars_at(here.station.slot, self.consist.car_count());
        let told = self.least.at(here.station.slot).min(most);
        Some(told.max(usize::from(self.waits && next == 1)))
    }

    /// Whether it stands at a stop with fewer cars than it leaves with (`0x004ac977`).
    fn lacks_cars(&self) -> bool {
        self.leaves_with()
            .is_some_and(|least| self.aboard.car_count() < least)
    }

    /// What it does at the stop where it stands: first it puts down what it brought, then it
    /// takes its cars (`0x004adf30`, `0x004ac6d0`).
    fn work(&self) -> Option<Work> {
        let trip = self.trip.as_ref().filter(|trip| trip.dwelling())?;
        let loads_for = self.loads_for?;
        Some(match trip.schedule_progress().1 > loads_for {
            true => Work::Unloading,
            false => Work::Loading,
        })
    }

    fn broken(&self) -> bool {
        let pulled = self.pulled.as_ref();
        pulled.is_some_and(|pulled| pulled.haul.trouble.is_some())
    }

    /// Where it stops next: at its next stop, or before it where it is served with what it
    /// is low on. `None` where it stands at a stop.
    fn runs_to(&self) -> Option<f64> {
        let (trip, pulled) = (self.trip.as_ref()?, self.pulled.as_ref());
        let stop = trip.next_stop_at()?;
        let low = pulled.filter(|pulled| pulled.haul.is_low());
        let place = low.and_then(|pulled| {
            let mut served = pulled.way.served.iter();
            served.find(|(at, supply)| {
                // By the first rules, of stations, one so near was taken for passed.
                let near = if *supply == Supply::ALL { 1.0 } else { 0.0 };
                *at > trip.movement.distance + near && pulled.haul.lacks(*supply)
            })
        });
        Some(place.map_or(stop, |(place, _)| place.min(stop)))
    }

    pub(super) fn consist(&self) -> &Consist {
        &self.consist
    }

    /// The way it came in the last tick: its path, and from where to where along it.
    pub(super) fn came(&self) -> Option<(&Path, f64, f64)> {
        let path = &self.trip.as_ref()?.movement.path;
        (self.moved > 0.0).then(|| (path, self.head() - self.moved, self.head()))
    }

    /// A year is over: its account goes to those before.
    pub(super) fn end_year(&mut self) {
        let profit = self.operating.profit();
        self.years = (Some(profit), self.years.1 + profit);
        self.past.insert(0, std::mem::take(&mut self.operating));
        self.past.truncate(YEARS_OF_TRAINS - 1);
    }

    /// Takes over the accounts of the years before the game began.
    fn keep_accounts(&mut self, books: &crate::standing::TrainBooks, year: Option<i32>) {
        let one = |[revenue, upkeep, fuel]: [f64; 3]| TrainOperating {
            revenue,
            fuel: -fuel,
            upkeep: -upkeep,
        };
        let bought = self.pulled.as_ref().map(|pulled| pulled.haul.bought);
        let age = year.zip(bought).map_or(0, |(year, bought)| year - bought);
        let age = usize::try_from(age).unwrap_or(0);
        let mut years = books.years.iter().copied().map(one).take(age + 1);
        self.operating = years.next().unwrap_or_default();
        self.past = years.take(YEARS_OF_TRAINS - 1).collect();
        self.years = (
            self.past.first().map(TrainOperating::profit),
            books.before.iter().sum(),
        );
        self.pace.0 = books.pace;
    }

    /// A month is over: its speed now is a tenth of its mean speed.
    fn end_month(&mut self, month: u32, rule: Option<&Rule>) {
        let (mean, last) = self.pace;
        if month <= last {
            return;
        }
        let trip = self.trip.as_ref();
        let speed = trip.filter(|trip| !trip.dwelling()).zip(rule);
        let speed = speed.map_or(0.0, |(trip, rule)| rule.mph(trip.movement.speed));
        let mean = if mean < 0.001 {
            speed
        } else {
            speed * 0.1 + mean * 0.9
        };
        self.pace = (mean, month);
    }

    fn served(&self) -> bool {
        let pulled = self.pulled.as_ref();
        pulled.is_some_and(|pulled| pulled.haul.is_served())
    }

    /// Where its next tick brings it and how fast it is then, in units a tick, if nothing
    /// is in its way.
    fn next(&self, rule: Option<&Rule>) -> Option<(f64, f64)> {
        let trip = self.trip.as_ref()?;
        let (Some(rule), Some(pulled)) = (rule, &self.pulled) else {
            return Some((trip.next_distance(), 0.0));
        };
        let Some(until) = self.runs_to() else {
            return Some((trip.movement.distance, 0.0));
        };
        let puller = rule.puller(&self.consist.locomotive, pulled.haul.bought)?;
        let from = (trip.movement.distance, rule.mph(trip.movement.speed));
        let (load, slopes) = (&pulled.load, &pulled.way.slopes);
        let (at, mph) = puller.run(load, slopes, &pulled.haul, from, until, rule.minutes);
        // For what it lacks it stands as it comes onto the piece, and does not creep on to
        // the middle as at a station.
        let before = until - rule.short;
        if trip.next_stop_at().is_some_and(|stop| until < stop) && at >= before {
            return Some((before.max(from.0), 0.0));
        }
        Some((at, rule.a_tick(mph)))
    }

    /// The line under the train with its head at `head`, and as far ahead of it
    /// and behind it as given.
    fn under(&self, behind: f64, head: f64, ahead: f64, double: &Double) -> Vec<Span> {
        let back = head - room(&self.consist) - behind;
        self.trip.as_ref().map_or_else(Vec::new, |trip| {
            spans(&trip.movement.path, back, head + ahead, double)
        })
    }

    fn head(&self) -> f64 {
        self.trip
            .as_ref()
            .map_or(0.0, |trip| trip.movement.distance)
    }
}

impl Fleet {
    pub(super) fn passed(&self) -> &Passed {
        &self.passed
    }

    /// What ran over the track before the game began.
    pub(super) fn ran_before(&mut self, line: &crate::standing::Line, month: u32) {
        let flat = |[x, z]: [f64; 2]| [x, z, 0.0];
        for ([a, b], count) in line.passed() {
            self.passed
                .put(in_order(key(&flat(a)), key(&flat(b))), count, month);
        }
    }

    /// The stations its trains stop at, each as often as one does.
    pub fn stops(&self) -> impl Iterator<Item = usize> + '_ {
        let stops = self.trains.iter().filter_map(|train| train.stops.as_ref());
        stops.flat_map(|(stops, _)| stops).copied()
    }

    /// A company without trains, by the rules of a version.
    pub fn of(version: u32) -> Fleet {
        Fleet {
            version,
            trains: Vec::new(),
            double: Double::default(),
            passed: Passed::default(),
            theirs: Legs::default(),
            record: None,
            fames: Vec::new(),
        }
    }

    pub fn record(&self) -> Option<f64> {
        self.record
    }

    pub fn fames(&self) -> &[Fame] {
        &self.fames
    }

    /// Takes over the record that the company has as the game begins.
    pub fn has_record(&mut self, record: f64) {
        if self.version >= SETS_RECORDS && record > 0.0 {
            self.record = Some(record);
        }
    }

    pub fn version(&self) -> u32 {
        self.version
    }

    /// Whether a build finds its trains' ways over every point of a place.
    fn over_twins(&self) -> bool {
        self.version >= OVER_TWINS
    }

    /// Whether its trains are billed as each week ends.
    fn by_the_week(&self) -> bool {
        self.version >= BY_THE_WEEK
    }

    /// What a train that is put at a stop unloads there: nothing. By earlier versions it
    /// took the time of an empty one that comes in.
    fn unloads_unmoved(&self) -> Option<f64> {
        (self.version < BY_THE_WEEK).then_some(0.0)
    }

    /// The way its trains brake over for a stop, in units.
    pub(super) fn brakes_over(&self) -> f64 {
        if self.version >= BRAKES_LATE {
            BRAKES_OVER
        } else {
            BRAKED_OVER
        }
    }

    /// How near a point a train may be to stand at it: in the first version it was
    /// taken for past it when the sums of the way's lengths differed at all.
    fn slack(&self) -> f64 {
        if self.version < 2 {
            0.0
        } else {
            SAME_PLACE
        }
    }

    /// What the company paid for its trains.
    pub fn paid(&self) -> f64 {
        self.trains.iter().map(|train| train.paid).sum()
    }

    /// Where a train stands that waits for stops, as far as that is known.
    pub fn stands(&self, id: usize) -> Option<WorldPoint> {
        self.position(id)
            .and_then(|index| self.trains[index].stands)
    }

    /// Some of the trains, which are this fleet's no more.
    pub fn part(&mut self, ids: &[usize]) -> Fleet {
        let all = std::mem::take(&mut self.trains).into_iter();
        let (go, stay) = all.partition(|train| ids.contains(&train.id));
        self.trains = stay;
        Fleet {
            trains: go,
            ..Fleet::of(self.version)
        }
    }

    pub fn paid_for(&self, id: usize) -> Option<f64> {
        self.position(id).map(|index| self.trains[index].paid)
    }

    /// Gives every running train the speed its locomotive has now.
    pub fn set_speeds(&mut self, speed: impl Fn(&str) -> Option<f64>) {
        for train in &mut self.trains {
            let speed = speed(&train.consist.locomotive);
            if let (Some(trip), Some(speed)) = (&mut train.trip, speed) {
                trip.movement.cruise = speed;
            }
        }
    }

    fn position(&self, id: usize) -> Option<usize> {
        self.trains.iter().position(|train| train.id == id)
    }

    pub(super) fn all_mut(&mut self) -> &mut [Owned] {
        &mut self.trains
    }

    pub(super) fn get(&self, id: usize) -> Option<&Owned> {
        self.position(id).map(|index| &self.trains[index])
    }

    pub fn is_empty(&self) -> bool {
        self.trains.is_empty()
    }

    pub(super) fn statuses(&self) -> Vec<TrainStatus<'_>> {
        let waits = self.version >= WAITS_FOR_CARS;
        let trains = self.trains.iter();
        trains.map(|train| train.status(waits)).collect()
    }

    /// The name that a record gave a train.
    pub(super) fn fame(&self, id: usize) -> Option<&str> {
        self.get(id)?.fame.as_deref()
    }

    pub(super) fn aboard(&self, id: usize) -> Option<&Aboard> {
        self.get(id).map(|train| &train.aboard)
    }

    /// How many trains are on their way to each station, and which each has come to that
    /// stands at one.
    pub(super) fn bound(&self) -> (BTreeMap<usize, usize>, Vec<usize>) {
        let (mut bound, mut there) = (BTreeMap::new(), Vec::new());
        for trip in self.trains.iter().filter_map(|train| train.trip.as_ref()) {
            let next = trip.schedule_progress().0;
            let slot = |stop: usize| Some(trip.schedule.stops.get(stop)?.station.slot);
            if let Some(slot) = slot(next) {
                *bound.entry(slot).or_insert(0) += 1;
            }
            if let Some(slot) = next
                .checked_sub(1)
                .filter(|_| trip.dwelling())
                .and_then(slot)
            {
                there.push(slot);
            }
        }
        (bound, there)
    }

    /// Puts a new locomotive, bought in a year for so much, before a train's cars.
    pub(super) fn renew(&mut self, id: usize, locomotive: &str, year: i32, paid: f64) {
        let Some(index) = self.position(id) else {
            return;
        };
        let brakes_over = self.brakes_over();
        let train = &mut self.trains[index];
        train.consist.locomotive = locomotive.to_string();
        train.paid = paid;
        if let Some(trip) = &mut train.trip {
            trip.consist.locomotive = locomotive.to_string();
        }
        if let Some(pulled) = &mut train.pulled {
            pulled.haul = Haul::braking_over(brakes_over, year);
        }
    }

    /// Runs every train for a tick. `worth` is what a train's cargo is worth,
    /// which decides who goes first where two meet, and `rule` how locomotives pull.
    /// `others` is the line that trains of other companies hold, where this one's may be:
    /// there a train of this one is a guest, and gives way whatever its priority is
    /// (`0x004b2580`).
    fn run(&mut self, worth: &dyn Fn(&Aboard) -> f64, rule: Option<&Rule>, others: &[Span]) {
        let count = self.trains.len();
        for index in 0..count {
            let train = &self.trains[index];
            let Some(trip) = &train.trip else {
                continue;
            };
            let state = if trip.dwelling() || train.served() {
                State::Standing
            } else if train.priority == Priority::Stopped {
                State::Stopped
            } else if train.state == State::Running {
                State::Running
            } else {
                // It takes the line under it when no other train has it.
                let own = train.under(0.0, train.head(), 1.0, &self.double);
                let held = self.trains.iter().enumerate().any(|(other, train)| {
                    other != index
                        && train.state == State::Running
                        && touch(&own, &train.under(0.0, train.head(), 0.0, &self.double))
                });
                if held || touch(&own, others) {
                    State::Waiting
                } else {
                    State::Running
                }
            };
            self.trains[index].state = state;
            self.trains[index].untried = false;
        }
        // Where each running train goes, if it is let.
        let mut nexts: Vec<Option<(f64, f64)>> = self
            .trains
            .iter()
            .map(|train| {
                let runs = train.state == State::Running;
                runs.then(|| train.next(rule)).flatten()
            })
            .collect();
        // One that gives way to another company's holds no line itself.
        let mut gives_way = vec![false; count];
        if !others.is_empty() {
            for ((train, next), gives) in self.trains.iter().zip(&mut nexts).zip(&mut gives_way) {
                let Some((to, _)) = *next else {
                    continue;
                };
                let head = train.head();
                *gives = touch(&train.under(0.0, head, to - head, &self.double), others);
                if *gives {
                    *next = None;
                }
            }
        }
        let mut halts = self.meetings(worth, &nexts);
        for ((halt, gives), train) in halts.iter_mut().zip(gives_way).zip(&self.trains) {
            if gives {
                *halt = Some(train.head());
            }
        }
        for ((train, halt), next) in self.trains.iter_mut().zip(halts).zip(nexts) {
            let (before, served) = (train.head(), train.served());
            let Some(trip) = &mut train.trip else {
                train.moved = 0.0;
                continue;
            };
            match (halt, train.state) {
                (Some(at), _) => {
                    trip.halt(at);
                    train.state = State::Waiting;
                }
                (None, State::Waiting) => trip.movement.wait(),
                (None, State::Stopped) => trip.halt(trip.movement.distance),
                (None, _) if served => trip.movement.wait(),
                (None, _) => {
                    match next.filter(|_| train.pulled.is_some() && rule.is_some()) {
                        Some(next) => trip.step_to(next),
                        None => trip.step(),
                    }
                    if trip.dwelling() || trip.finished() {
                        train.state = State::Standing;
                    }
                }
            }
            train.moved = train.head() - before;
        }
    }

    /// The line its running trains hold and come to in a tick, for a fleet of guests on it:
    /// with their points and their double track. `cut` adds the points where the guests'
    /// track joins.
    pub(super) fn held(
        &self,
        guests: &Fleet,
        cut: impl Fn(&[WorldPoint]) -> Vec<WorldPoint>,
    ) -> Vec<Span> {
        let mut held = Vec::new();
        for train in &self.trains {
            let Some(trip) = train
                .trip
                .as_ref()
                .filter(|_| train.state == State::Running)
            else {
                continue;
            };
            let (path, head) = (&trip.movement.path, train.head());
            let ahead = trip.movement.speed.max(1.0);
            let (from, to) = (head - room(&train.consist), head + ahead);
            // Only the legs it is on, with the points of the joints.
            let along = &path.cumulative;
            let first = along.partition_point(|at| *at <= from.max(0.0));
            let first = first.saturating_sub(1);
            let last = along.partition_point(|at| *at < to).min(along.len() - 1);
            if last <= first {
                continue;
            }
            let line: Vec<WorldPoint> = path.points[first..=last]
                .iter()
                .map(|[x, z, _]| [*x, *z])
                .collect();
            let line = cut(&line);
            let points = line.iter().map(|[x, z]| [*x, *z, 0.0]).collect();
            let Some(under) = Path::from_points(vec![0; line.len()], points) else {
                continue;
            };
            let start = along[first];
            held.extend(spans(&under, from - start, to - start, &guests.double));
        }
        held
    }

    /// Where in this tick a train has to stop for another, by train.
    fn meetings(
        &self,
        worth: &dyn Fn(&Aboard) -> f64,
        nexts: &[Option<(f64, f64)>],
    ) -> Vec<Option<f64>> {
        let mut halts = vec![None; self.trains.len()];
        // From where to where each running train goes, if it is let.
        let ways: Vec<Option<(f64, f64)>> = self
            .trains
            .iter()
            .zip(nexts)
            .map(|(train, next)| next.map(|(to, _)| (train.head(), to)))
            .collect();
        let reach: Vec<Vec<Span>> = self
            .trains
            .iter()
            .zip(&ways)
            .map(|(train, way)| {
                way.map_or_else(Vec::new, |(from, to)| {
                    train.under(0.0, from, to - from, &self.double)
                })
            })
            .collect();
        // Who is on each stretch, so that only those are compared.
        let mut on: HashMap<[Key; 2], Vec<(usize, &Span)>> = HashMap::default();
        for (train, spans) in reach.iter().enumerate() {
            for span in spans {
                on.entry(span.ends).or_default().push((train, span));
            }
        }
        let near = |a: usize| {
            let mut spans = reach[a].iter();
            spans.any(|span| {
                on[&span.ends]
                    .iter()
                    .any(|(b, other)| a != *b && span.touches(other))
            })
        };
        let mut running: Vec<usize> = (0..reach.len()).filter(|train| near(*train)).collect();
        if running.is_empty() {
            return halts;
        }
        let at = |train: usize, slice: u32| {
            let (from, to) = ways[train].expect("a running train");
            from + (to - from) * f64::from(slice) / f64::from(SLICES)
        };
        for slice in 1..=SLICES {
            for train in running.clone() {
                // The head's own step onto the line another holds. Trains later
                // in the list are still where the last slice left them.
                for other in running.clone() {
                    if other == train || !running.contains(&train) || !running.contains(&other) {
                        continue;
                    }
                    let own = &self.trains[train];
                    let trip = own.trip.as_ref().expect("a running train");
                    let (from, to) = (at(train, slice - 1), at(train, slice));
                    let step = spans(&trip.movement.path, from, to, &self.double);
                    let stands = at(other, if other < train { slice } else { slice - 1 });
                    let held = self.trains[other].under(0.0, stands, 0.0, &self.double);
                    if !touch(&step, &held) {
                        continue;
                    }
                    // Nobody gets past one that has broken down.
                    let blocked = self.trains[other].broken();
                    let first = !blocked && goes_first(own, &self.trains[other], worth);
                    let (stops, place) = if first {
                        (other, stands)
                    } else {
                        (train, at(train, slice - 1))
                    };
                    halts[stops] = Some(place);
                    running.retain(|train| *train != stops);
                }
            }
        }
        halts
    }
}

/// What a tick's running did to the trains.
struct Wear {
    draws: SplitMix64,
    /// Dollars for the fuel of a week that ends.
    fuel: f64,
    /// Trains that broke down, whether they crashed, and their locomotives.
    mishaps: Vec<(usize, bool, String)>,
    /// Those that will not run again.
    gone: Vec<usize>,
}

/// Lets the trains use up what they take along over the way they came in a tick, break
/// down and be repaired.
fn wear(
    fleet: &mut Fleet,
    rule: &Rule,
    (draws, breaks): (Option<SplitMix64>, bool),
    bills: bool,
    has_costs: bool,
) -> Wear {
    let mut wear = Wear {
        draws: draws.unwrap_or(SplitMix64::new(0)),
        fuel: 0.0,
        mishaps: Vec::new(),
        gone: Vec::new(),
    };
    let when = (rule.month, fleet.trains.len());
    let quicker = crate::pull::quicker(rule.outside[0].year);
    for train in &mut fleet.trains {
        let (head, stop) = (train.head(), train.runs_to());
        // Come to a place it does not stop at but for what it lacks.
        let stands = train.trip.as_ref().is_some_and(|trip| {
            let on_the_way = !trip.dwelling() && !trip.finished();
            on_the_way && trip.movement.speed == 0.0 && train.state != State::Stopped
        });
        let halts = stands && train.moved > 0.0 && train.state == State::Running;
        let Some(pulled) = &mut train.pulled else {
            continue;
        };
        let bought = pulled.haul.bought;
        let Some(puller) = rule.puller(&train.consist.locomotive, bought) else {
            continue;
        };
        let well = pulled.haul.trouble.is_none();
        let haul = &mut pulled.haul;
        if haul.suffer(rule.minutes) && haul.trouble.is_some() {
            wear.gone.push(train.id);
        }
        if train.moved > 0.0 {
            let way = (head - train.moved, head);
            let on_theirs = train
                .trip
                .as_ref()
                .is_some_and(|trip| is_among(&trip.movement.path, head, &fleet.theirs));
            // Where none breaks down nothing is drawn for it.
            let draw = || match breaks {
                true => wear.draws.unit(),
                false => f64::INFINITY,
            };
            let when = (when.0, when.1, on_theirs);
            haul.pass(&puller, &pulled.load, &pulled.way.slopes, way, when, draw);
        }
        if let Some(trouble) = haul.trouble.filter(|_| well) {
            let name = train.consist.locomotive.clone();
            wear.mishaps.push((train.id, trouble.crash, name));
        }
        haul.stands_for_service(rule.minutes);
        // At a tower or a shed it is served too where it came to stand behind another train.
        // By the first rules, of stations, it went on without.
        let mut served = pulled.way.served.iter();
        let here = served.find(|(at, supply)| match *supply == Supply::ALL {
            true => halts && *at == head,
            false => stands && (-1.0..=rule.short + 1.0).contains(&(*at - head)),
        });
        if let Some((_, supply)) = here.filter(|_| !haul.is_served()) {
            if haul.lacks(*supply) {
                haul.stops_for_service(quicker, *supply);
            }
        }
        if let (Some(trip), Some(stop)) = (&train.trip, stop) {
            haul.nears(stop - head, rule.mph(trip.movement.speed));
        }
        if bills {
            let charge = haul.bill(&puller);
            wear.fuel += charge;
            if has_costs {
                train.operating.fuel += charge;
            }
        }
    }
    wear
}

/// Whether the stretch of a way at a distance along it is one of those.
fn is_among(path: &Path, at: f64, legs: &Legs) -> bool {
    if legs.is_empty() {
        return false;
    }
    let along = &path.cumulative;
    let leg = along.partition_point(|point| *point < at);
    let leg = leg.clamp(1, along.len().max(2) - 1) - 1;
    let ends = path.points.get(leg).zip(path.points.get(leg + 1));
    ends.is_some_and(|(a, b)| legs.contains_key(&in_order(key(a), key(b))))
}

pub(super) fn in_order(a: Key, b: Key) -> [Key; 2] {
    if a <= b {
        [a, b]
    } else {
        [b, a]
    }
}

/// Whether a train that comes to another's line goes on and the other stops
/// (`0x004b2580`): the one with the dearer cargo, else the faster, else the one
/// that comes. Before all that goes the priority the player gave each.
fn goes_first(comes: &Owned, holds: &Owned, worth: &dyn Fn(&Aboard) -> f64) -> bool {
    if comes.priority != holds.priority {
        return comes.priority > holds.priority;
    }
    let [own, other] = [comes, holds].map(|train| worth(&train.aboard));
    if (own - other).abs() > LIKE_WORTH {
        return own > other;
    }
    let speed = |train: &Owned| train.trip.as_ref().map_or(0.0, |trip| trip.movement.speed);
    speed(comes) >= speed(holds)
}

/// The ways found so far, by chain and the two points in it.
type Known = HashMap<(usize, usize, usize), Option<Vec<usize>>>;

/// The track with what is needed to find trains' ways on it again.
struct Ground {
    chains: Vec<Chain>,
    places: Vec<StationPlace>,
    /// Each point's chain and index in it.
    at: HashMap<Key, (usize, usize)>,
    /// The neighbouring points of the chains, both ways.
    next: HashSet<(usize, usize, usize)>,
    /// Whether a way is looked for over every point of a place where it is not found over
    /// the first. Two branches that leave a line over the same ground have points of their
    /// own there.
    twins: bool,
    paths: Vec<Vec<WorldPoint>>,
    /// Each chain's stretches, and the ways found over them: trains share them.
    roads: Vec<OnceCell<Roads>>,
    known: RefCell<Known>,
}

impl Ground {
    fn of(rails: &Rails) -> Ground {
        let chains = rails.chains();
        let mut at = HashMap::default();
        let mut next = HashSet::default();
        for (chain, found) in chains.iter().enumerate() {
            for (index, (_, [x, z])) in found.points.iter().enumerate() {
                at.entry(key(&[*x, *z, 0.0])).or_insert((chain, index));
            }
            for pair in found.lines.iter().flat_map(|line| line.points.windows(2)) {
                next.insert((chain, pair[0], pair[1]));
                next.insert((chain, pair[1], pair[0]));
            }
        }
        Ground {
            places: rails.places(&chains),
            roads: chains.iter().map(|_| OnceCell::new()).collect(),
            known: RefCell::default(),
            chains,
            at,
            next,
            twins: false,
            paths: rails.network.paths().to_vec(),
        }
    }

    /// Where the stations stand.
    fn stations(&self) -> HashSet<Key> {
        let point = |place: &StationPlace| {
            let (_, [x, z]) = self.chains[place.chain].points[place.point];
            key(&[x, z, 0.0])
        };
        self.places.iter().map(point).collect()
    }

    /// The way from one point of a chain to another ([`Chain::way`]).
    fn way(&self, chain: usize, from: usize, to: usize) -> Option<Vec<usize>> {
        let mut known = self.known.borrow_mut();
        let found = known.entry((chain, from, to)).or_insert_with(|| {
            let roads = self.roads[chain].get_or_init(|| self.chains[chain].roads());
            self.chains[chain].way_over(roads, from, to)
        });
        found.clone()
    }

    fn find(&self, point: &[f64; 3]) -> Option<(usize, usize)> {
        self.at.get(&key(point)).copied()
    }

    /// The points of the track along `line`, which was a way on it before
    /// something was built or taken away: a point may have come or gone on it.
    /// `None` where the track is gone.
    fn follow(&self, line: &[[f64; 3]]) -> Option<(usize, Vec<usize>)> {
        let found = self.follow_firsts(line);
        found.or_else(|| self.twins.then(|| self.follow_twins(line)).flatten())
    }

    /// The same over any point of each place: the ways to all points of one are kept until
    /// the line decides between them.
    fn follow_twins(&self, line: &[[f64; 3]]) -> Option<(usize, Vec<usize>)> {
        let (first, rest) = line.split_first()?;
        let (chain, _) = self.find(first)?;
        self.find(line.last()?)?;
        let points = &self.chains[chain].points;
        let mut places: HashMap<Key, Vec<usize>> = HashMap::default();
        for (index, (_, [x, z])) in points.iter().enumerate() {
            places.entry(key(&[*x, *z, 0.0])).or_default().push(index);
        }
        let long = |leg: &[usize]| crate::track::distance(points[leg[0]].1, points[leg[1]].1);
        // The way on from one point to another over so long a piece of the line.
        let on = |from: usize, to: usize, walked: f64| {
            if self.next.contains(&(chain, from, to)) {
                return Some(vec![from, to]);
            }
            let around = self.way(chain, from, to)?;
            let length: f64 = around.windows(2).map(long).sum();
            ((length - walked).abs() <= 0.5).then_some(around)
        };
        let begins = places.get(&key(first))?.iter();
        let mut ways: Vec<Vec<usize>> = begins.map(|begin| vec![*begin]).collect();
        let (mut last, mut walked) = (first, 0.0);
        for at in rest {
            walked += crate::exact::hypot(at[0] - last[0], at[1] - last[1]);
            last = at;
            let Some(there) = places.get(&key(at)) else {
                continue;
            };
            let to_one = |to: &usize| {
                ways.iter().find_map(|way| {
                    let around = on(*way.last()?, *to, walked)?;
                    Some([way.as_slice(), &around[1..]].concat())
                })
            };
            ways = there.iter().filter_map(to_one).collect();
            walked = 0.0;
        }
        Some((chain, ways.into_iter().next()?))
    }

    fn follow_firsts(&self, line: &[[f64; 3]]) -> Option<(usize, Vec<usize>)> {
        let (chain, first) = self.find(line.first()?)?;
        self.find(line.last()?)?;
        let mut way = vec![first];
        let mut walked = 0.0;
        for pair in line.windows(2) {
            walked += crate::exact::hypot(pair[1][0] - pair[0][0], pair[1][1] - pair[0][1]);
            let Some((_, to)) = self.find(&pair[1]).filter(|found| found.0 == chain) else {
                continue;
            };
            let from = *way.last().expect("it has the first");
            if self.next.contains(&(chain, from, to)) {
                way.push(to);
            } else {
                let points = &self.chains[chain].points;
                let around = self.way(chain, from, to)?;
                let length: f64 = around
                    .windows(2)
                    .map(|leg| crate::track::distance(points[leg[0]].1, points[leg[1]].1))
                    .sum();
                if (length - walked).abs() > 0.5 {
                    return None;
                }
                way.extend(&around[1..]);
            }
            walked = 0.0;
        }
        Some((chain, way))
    }

    /// A station's chain and point.
    fn place(&self, station: usize) -> Option<(usize, usize)> {
        let place = self.places.iter().find(|place| place.station == station)?;
        Some((place.chain, place.point))
    }
}

/// The points of its way, still there, between which a train stands.
fn around(ground: &Ground, trip: &Train, moved: f64, slack: f64) -> Option<(usize, usize)> {
    let old = &trip.movement.path;
    let head = trip.movement.distance;
    let back = (head - room(&trip.consist) - moved.max(0.0)).max(0.0);
    let stands = |index: &usize| ground.find(&old.points[*index]).is_some();
    let tail = (0..old.points.len())
        .rev()
        .find(|index| old.cumulative[*index] <= back && stands(index))?;
    let ahead = (tail..old.points.len())
        .find(|index| old.cumulative[*index] >= head - slack && stands(index))?;
    Some((tail, ahead))
}

/// Whether the track under a train is there.
fn has_track(ground: &Ground, trip: &Train, moved: f64, slack: f64) -> bool {
    around(ground, trip, moved, slack).is_some_and(|(tail, ahead)| {
        let under = &trip.movement.path.points[tail..=ahead];
        ground.follow(under).is_some()
    })
}

/// The trip of a train that runs on from where it is, over the track as it is
/// now. With `to` it goes to that stop of `route`; otherwise it keeps to
/// its leg, if that still stands, and takes the ways of `route` from its next
/// stop. `None` where its track is gone or does not lead to the stops. A point
/// `slack` behind its head is one it is at.
fn run_on(
    ground: &Ground,
    trip: &Train,
    moved: f64,
    route: &Route,
    to: Option<usize>,
    slack: f64,
) -> Option<Train> {
    let old = &trip.movement.path;
    let head = trip.movement.distance;
    let (tail, ahead) = around(ground, trip, moved, slack)?;
    let (chain, mut way) = ground.follow(&old.points[tail..=ahead])?;
    let at = *way.last().expect("the head's point");
    let anchor = |stop: usize| {
        let (found, point) = ground.place(route.way.1.stops[stop].station.slot)?;
        (found == chain).then_some(point)
    };
    let (next, _) = trip.schedule_progress();
    // The stop of the route from which on it is taken as it is.
    let joins = if let Some(to) = to {
        way.extend(&ground.way(chain, at, anchor(to)?)?[1..]);
        to
    } else if trip.dwelling() {
        if anchor(next - 1)? != at {
            return None;
        }
        next - 1
    } else {
        let end = trip.schedule.stops.get(next)?.distance;
        let last = old.cumulative.partition_point(|along| *along < end);
        let kept = (last >= ahead)
            .then(|| ground.follow(old.points.get(ahead..=last)?))
            .flatten();
        let onward = match kept {
            Some((_, leg)) if leg.last() == Some(&anchor(next)?) => leg,
            _ => {
                let leg = ground.way(chain, at, anchor(next)?)?;
                let turns = leg.len() > 1 && way.len() > 1 && leg[1] == way[way.len() - 2];
                if turns {
                    return None;
                }
                leg
            }
        };
        way.extend(&onward[1..]);
        next
    };
    let base = way.len() - 1;
    let (mut pieces, mut points) = way_points(&ground.chains[chain], &ground.paths, &way);
    let from = route.offsets[joins];
    let (onward, stops) = &route.way;
    pieces.extend(&onward.pieces[from + 1..]);
    points.extend(&onward.points[from + 1..]);
    let path = Path::from_points(pieces, points)?;
    let mut schedule = stops.clone();
    for (index, stop) in schedule.stops.iter_mut().enumerate() {
        stop.distance = if index >= joins {
            path.cumulative[base + route.offsets[index] - from]
        } else {
            // Passed: only kept in its place.
            (trip.schedule.stops[index].distance - old.cumulative[tail]).max(0.0)
        };
    }
    let distance = head - old.cumulative[tail];
    Some(match to {
        Some(to) => {
            // Those before it are passed, or left out.
            for stop in &mut schedule.stops[..to] {
                stop.distance = stop.distance.min(distance);
            }
            trip.sent_on(schedule, path, distance, to)
        }
        None => trip.laid_again(schedule, path, distance),
    })
}

/// The trip after one that has ended where the route begins, with the line
/// under the train behind it. `None` where the route begins elsewhere.
fn begin_again(ended: &Train, moved: f64, route: &Route) -> Option<Train> {
    let old = &ended.movement.path;
    let (onward, stops) = &route.way;
    if key(old.points.last()?) != key(onward.points.first()?) {
        return None;
    }
    let back = old.length() - room(&ended.consist) - moved;
    let tail = old
        .cumulative
        .partition_point(|along| *along <= back)
        .saturating_sub(1);
    let mut pieces = old.pieces[tail..].to_vec();
    let mut points = old.points[tail..].to_vec();
    let base = points.len() - 1;
    pieces.extend(&onward.pieces[1..]);
    points.extend(&onward.points[1..]);
    let path = Path::from_points(pieces, points)?;
    let mut schedule = stops.clone();
    for (stop, offset) in schedule.stops.iter_mut().zip(&route.offsets) {
        stop.distance = path.cumulative[base + offset];
    }
    let start = path.cumulative[base];
    let mut next = Train::new(ended.consist.clone(), stops.clone(), onward.clone())?;
    next.movement.cruise = ended.movement.cruise;
    Some(next.set_back(schedule, path, start))
}

/// The trip of a train that stood without stops, to the first of its route from the point of
/// the track next to where it stood, as in the original. `None` where that is no way away.
fn from_where_it_stands(
    ground: &Ground,
    consist: &Consist,
    at: WorldPoint,
    route: &Route,
) -> Option<Train> {
    let first = route.way.1.stops[0].station.slot;
    let (chain, stop) = ground.place(first)?;
    let points = ground.chains[chain].points.iter().enumerate();
    let far = |point: &(ChainPoint, WorldPoint)| crate::track::distance(point.1, at);
    let (here, near) = points.min_by(|a, b| far(a.1).total_cmp(&far(b.1)))?;
    if far(near) > WORLD_UNITS_PER_CELL {
        return None;
    }
    let long = |way: &Vec<usize>| -> f64 {
        let points = &ground.chains[chain].points;
        let legs = way.windows(2);
        legs.map(|leg| crate::track::distance(points[leg[0]].1, points[leg[1]].1))
            .sum()
    };
    // Of points on one place the one with the shortest way: from another it would go to
    // where they part and back.
    let all = ground.chains[chain].points.iter().enumerate();
    let twins = all.filter(|(index, (_, at))| ground.twins && *index != here && *at == near.1);
    let begins = std::iter::once(here).chain(twins.map(|(index, _)| index));
    let ways = begins.filter_map(|from| ground.way(chain, from, stop));
    let way = ways.min_by(|a, b| long(a).total_cmp(&long(b)));
    let way = way.filter(|way| way.len() > 1)?;
    let (pieces, points) = way_points(&ground.chains[chain], &ground.paths, &way);
    let path = Path::from_points(pieces, points)?;
    let mut stops = route.way.1.stops[..2].to_vec();
    (stops[0].distance, stops[1].distance) = (0.0, path.length());
    let schedule = Schedule::new(stops, path.length())?;
    let stood = Train::new(consist.clone(), schedule, path)?;
    run_on(ground, &stood, 0.0, route, Some(0), 0.0)
}

/// The cars of a train that was taken over, as the window's own purchase names them.
const STANDING_CAR: &str = "Boxcar";
/// The ticks it is told to stand at a stop, as the window's own orders say.
pub(super) const STANDING_DWELL: u64 = DEFAULT_DWELL_TICKS;

/// The trip of a train that stands on the map, at rest where it is: on the leg to the stop
/// it is bound for. `None` where it is not on that leg, within a cell.
///
/// The original's is bound for the stop it stands at until it leaves
/// (`docs/evidence/several-trains-v1.md`), so where `stands` one that is still within a cell
/// of that stop is at it.
fn on_its_way(
    consist: &Consist,
    route: &Route,
    train: &crate::standing::Train,
    stands: bool,
) -> Option<Train> {
    let (at, next) = (train.at?, train.next?);
    let (path, schedule) = &route.way;
    // The ring's last stop is the first one again.
    let bound = next;
    let next = if next == 0 {
        route.offsets.len() - 1
    } else {
        next
    };
    let legs = route.offsets[next - 1]..route.offsets[next];
    let place = |leg: usize| {
        let ([ax, az, _], [bx, bz, _]) = (path.points[leg], path.points[leg + 1]);
        let near = crate::track::nearest_on_segment(at, [ax, az], [bx, bz]);
        let along = path.cumulative[leg] + crate::track::distance([ax, az], near);
        (crate::track::distance(at, near), along)
    };
    let (gap, along) = legs.map(place).min_by(|a, b| a.0.total_cmp(&b.0))?;
    if gap > WORLD_UNITS_PER_CELL {
        return None;
    }
    if stands && train.speed == 0.0 {
        let end = path.cumulative[route.offsets[next]];
        if end - along <= WORLD_UNITS_PER_CELL {
            let stop = path.cumulative[route.offsets[bound]];
            return Train::starting_at(consist.clone(), schedule.clone(), path.clone(), stop);
        }
    }
    // One that has hardly left stands at the stop.
    let left = path.cumulative[route.offsets[next - 1]];
    let along = if along - left < VEHICLE_SPACE {
        left
    } else {
        along
    };
    let along = along.min(path.cumulative[route.offsets[next]] - 1.0);
    Train::starting_at(consist.clone(), schedule.clone(), path.clone(), along)
}

/// Stops in a ring: a train goes back to its first stop from its last, as the
/// original's do.
fn ring(stops: &[usize]) -> Vec<usize> {
    let mut stops = stops.to_vec();
    if stops.len() > 1 && stops.first() != stops.last() {
        stops.extend(stops.first().copied());
    }
    stops
}

impl Session {
    /// Lets the company own several trains, a boot input: on a map start, before
    /// any order, or `None`. A purchase then adds a train, and a build or a new
    /// schedule for one leaves the others running.
    pub fn with_trains(self) -> Option<Session> {
        self.with_trains_of(TRAINS_VERSION)
    }

    /// [`Session::with_trains`] by the rules of an earlier version, for a game that
    /// was started with it.
    pub fn with_trains_of(mut self, version: u32) -> Option<Session> {
        self.start?;
        if !(1..=TRAINS_VERSION).contains(&version) {
            return None;
        }
        if !self.orders.is_empty() || self.tick != 0 {
            return None;
        }
        self.fleet = Some(Fleet::of(version));
        self.trains_leave = version >= NO_LONGER;
        self.empties_go_on = version >= EMPTIES_GO_ON;
        self.boot_digest.take();
        Some(self)
    }

    /// Whether a train leaves a stop as soon as its work there is done (`trains` 6).
    pub fn trains_leave_at_once(&self) -> bool {
        self.trains_leave
    }

    /// Whether the company can own several trains in this game.
    pub fn has_several_trains(&self) -> bool {
        self.fleet.is_some()
    }

    /// The company's trains as they are now, in the order they were bought. In
    /// a game with one train at a time it is that one.
    pub fn trains(&self) -> Vec<TrainStatus<'_>> {
        let Some(fleet) = &self.fleet else {
            let one = self.player_consist.as_ref().map(|consist| TrainStatus {
                id: self.player_train_id,
                consist,
                route: self.player_route.as_ref(),
                trip: self.player_train.as_ref(),
                drawn: self.player_train.as_ref().or(self.ended.as_ref()),
                moved: self.moved[0],
                waiting: false,
                famous: false,
                priority: None,
                stopped: false,
                work: None,
                choices: None,
                least: None,
                loaded: self.carriage.as_ref().map_or(0, |one| one.car_count()),
                waits_for_cars: false,
                last: self.receipts.last(),
                operating: None,
                profits: None,
                haul: None,
                past: &[],
                mean_speed: None,
            });
            return one.into_iter().collect();
        };
        fleet.statuses()
    }

    /// How far the competitor's train came in the last tick.
    pub fn competitor_moved(&self) -> f64 {
        self.moved[1]
    }

    /// What one of the trains carries, by cargo.
    pub fn aboard_train(&self, id: usize) -> Vec<CargoLine> {
        let Some(carriage) = &self.carriage else {
            return Vec::new();
        };
        match &self.fleet {
            None if id == self.player_train_id => carriage.aboard(),
            None => Vec::new(),
            Some(fleet) => fleet.position(id).map_or_else(Vec::new, |index| {
                carriage.cargo_of(&fleet.trains[index].aboard)
            }),
        }
    }

    /// What each car of a train of the fleet holds, from the first behind the locomotive.
    pub fn cars_aboard(&self, id: usize) -> Vec<CargoLine> {
        let (Some(carriage), Some(fleet)) = (&self.carriage, &self.fleet) else {
            return Vec::new();
        };
        let train = fleet.position(id).map(|index| &fleet.trains[index]);
        train.map_or_else(Vec::new, |train| carriage.each_car(&train.aboard))
    }

    /// What a fleet train's cargo is worth after allowing for the days in motion.
    /// A train at a stop reports its stored car values through [`Self::aboard_train`].
    pub fn aboard_value_in_motion(&self, id: usize) -> Option<f64> {
        let carriage = self.carriage.as_ref()?;
        let fleet = self.fleet.as_ref()?;
        let train = &fleet.trains[fleet.position(id)?];
        if train.trip.as_ref()?.dwelling() || train.moved <= 0.0 {
            return None;
        }
        Some(carriage.worth(&train.aboard, self.tick))
    }

    /// The stops a train was told, as an `AssignSchedule` has them. `None` before it has any.
    pub fn stops_of(&self, train: usize) -> Option<(&[usize], u64)> {
        let owned = self.fleet.as_ref()?.get(train)?;
        let (stops, dwell) = owned.stops.as_ref()?;
        Some((stops, *dwell))
    }

    /// Checks a `RetireTrain` as [`Session::apply`] would, without applying it.
    pub fn check_retire(&self, train: usize) -> Result<(), RetireRefusal> {
        self.has_train(train)?;
        match self.bars_now().retiring {
            true => Err(RetireRefusal::Barred),
            false => Ok(()),
        }
    }

    /// Whether the company has the train, in a game with several.
    pub(super) fn has_train(&self, train: usize) -> Result<(), RetireRefusal> {
        let fleet = self.fleet.as_ref().ok_or(RetireRefusal::OneTrain)?;
        let found = fleet.position(train);
        found
            .map(|_| ())
            .ok_or(RetireRefusal::UnknownTrain { train })
    }

    /// Checks a `ChooseCargo` as [`Session::apply`] would, without applying it: the
    /// choice with its cargoes' names as the map has them.
    pub fn check_cargo(
        &self,
        train: usize,
        station: Option<usize>,
        cargo: &CargoChoice,
    ) -> Result<CargoChoice, CargoRefusal> {
        let carriage = self.carriage.as_ref().filter(|_| self.has_express());
        let (Some(fleet), Some(carriage)) = (&self.fleet, carriage) else {
            return Err(CargoRefusal::GoodsAlone);
        };
        let index = fleet.position(train);
        let index = index.ok_or(CargoRefusal::UnknownTrain { train })?;
        if let Some(station) = station {
            let stops = fleet.trains[index].stops.as_ref();
            if !stops.is_some_and(|(stops, _)| stops.contains(&station)) {
                return Err(CargoRefusal::NoStop { station });
            }
        }
        if matches!(cargo, CargoChoice::Named(names) if names.is_empty()) {
            return Err(CargoRefusal::NothingNamed);
        }
        if matches!(cargo, CargoChoice::Cars(cars) if cars.len() > MOST_CARS) {
            return Err(CargoRefusal::TooManyCars);
        }
        let known = carriage.know_choice(self.tick, cargo);
        known.map_err(|cargo| CargoRefusal::NotTraded { cargo })
    }

    /// Checks a `WaitForCars` as [`Session::apply`] would, without applying it.
    pub fn check_least(
        &self,
        train: usize,
        station: Option<usize>,
        cars: usize,
    ) -> Result<(), CargoRefusal> {
        let waits = |fleet: &&Fleet| fleet.version() >= WAITS_FOR_CARS;
        let fleet = self.fleet.as_ref().filter(waits);
        let fleet = fleet.filter(|_| self.carriage.is_some());
        let fleet = fleet.ok_or(CargoRefusal::NoWaiting)?;
        let index = fleet.position(train);
        let owned = &fleet.trains[index.ok_or(CargoRefusal::UnknownTrain { train })?];
        if let Some(station) = station {
            let stops = owned.stops.as_ref();
            if !stops.is_some_and(|(stops, _)| stops.contains(&station)) {
                return Err(CargoRefusal::NoStop { station });
            }
        }
        let (own, choices) = (owned.consist.car_count(), &owned.choices);
        let most = &choices.most;
        let room = match station {
            Some(station) => choices.told_at(station, own),
            None => {
                let single = most.at.keys().chain(choices.at.keys());
                let single = single.map(|station| choices.told_at(*station, own)).max();
                let all = match &choices.all {
                    CargoChoice::Cars(cars) => cars.len(),
                    _ => most.all.unwrap_or(own).min(MOST_CARS),
                };
                single.map_or(all, |single| single.max(all))
            }
        };
        if cars > room {
            return Err(CargoRefusal::TooFewCars { cars: room });
        }
        Ok(())
    }

    /// Checks a `TakeCars` as [`Session::apply`] would, without applying it.
    pub fn check_most(
        &self,
        train: usize,
        station: Option<usize>,
        cars: usize,
    ) -> Result<(), CargoRefusal> {
        // The same trains can be told so, and the same of their stops.
        self.check_least(train, station, 0)?;
        match cars > MOST_CARS {
            true => Err(CargoRefusal::TooFewCars { cars: MOST_CARS }),
            false => Ok(()),
        }
    }

    pub(super) fn take_cars(&mut self, id: usize, station: Option<usize>, cars: usize) {
        let Some(fleet) = &mut self.fleet else {
            return;
        };
        let Some(index) = fleet.position(id) else {
            return;
        };
        let most = &mut fleet.trains[index].choices.most;
        match station {
            Some(station) => {
                most.at.insert(station, cars);
            }
            None => {
                *most = MostCars {
                    all: Some(cars),
                    ..MostCars::default()
                }
            }
        }
    }

    /// Tells a train which cars that carry nothing it leaves a stop with, or all of them.
    pub(super) fn add_cars(&mut self, id: usize, station: Option<usize>, extras: Extras) {
        let Some(fleet) = &mut self.fleet else {
            return;
        };
        let Some(index) = fleet.position(id) else {
            return;
        };
        let extra = &mut fleet.trains[index].choices.extra;
        match station {
            Some(station) => {
                extra.at.insert(station, extras);
            }
            None => {
                *extra = ExtraCars {
                    all: extras,
                    ..ExtraCars::default()
                }
            }
        }
    }

    pub(super) fn set_priority(&mut self, id: usize, priority: Priority) {
        if let Some(fleet) = &mut self.fleet {
            if let Some(index) = fleet.position(id) {
                fleet.trains[index].priority = priority;
            }
        }
    }

    pub(super) fn wait_for(&mut self, id: usize, station: Option<usize>, cars: usize) {
        let Some(fleet) = &mut self.fleet else {
            return;
        };
        let Some(index) = fleet.position(id) else {
            return;
        };
        let least = &mut fleet.trains[index].least;
        match station {
            Some(station) => {
                least.at.insert(station, cars);
            }
            None => {
                *least = LeastCars {
                    all: cars,
                    ..LeastCars::default()
                }
            }
        }
    }

    pub(super) fn choose_cargo(&mut self, id: usize, station: Option<usize>, choice: CargoChoice) {
        let Some(fleet) = &mut self.fleet else {
            return;
        };
        let Some(index) = fleet.position(id) else {
            return;
        };
        let train = &mut fleet.trains[index];
        match station {
            Some(station) => {
                train.choices.at.insert(station, choice);
            }
            None => {
                train.choices.all = choice;
                train.choices.at.clear();
            }
        }
        if let (Some(carriage), Some((stops, _))) = (&self.carriage, &train.stops) {
            carriage.announce(self.tick, stops, &train.choices);
        }
    }

    /// Every train the company has to keep.
    pub(super) fn consists(&self) -> Vec<&Consist> {
        match &self.fleet {
            Some(fleet) => fleet.trains.iter().map(|train| &train.consist).collect(),
            None => self.player_consist.iter().collect(),
        }
    }

    /// The train bought last, in a game with several, if the company still has
    /// it, and its trip.
    pub(super) fn newest(&self) -> Option<(TrainStatus<'_>, &Option<Train>)> {
        let fleet = self.fleet.as_ref()?;
        let train = &fleet.trains[fleet.position(self.player_train_id)?];
        Some((train.status(fleet.version() >= WAITS_FOR_CARS), &train.trip))
    }

    /// How much of each way between the stops of a schedule, and back to the first, would lie
    /// on other companies' lines, 0 to 1: that part of what the trip brings is theirs
    /// ([`Over`]). `None` where there is no such way, and where no track is joined to another's.
    /// It changes nothing.
    pub fn share_of_others(&self, train: usize, stops: &[usize]) -> Option<Vec<f64>> {
        let legs = self.legs_of_others();
        if legs.is_empty() {
            return None;
        }
        let route = self.way_of(train, stops, 0).ok()?;
        let (path, schedule) = &route.way;
        let ways = schedule.stops.windows(2).map(|pair| {
            let mut over = Over::default();
            over.add(path, (pair[0].distance, pair[1].distance), &legs);
            over.parts().map(|(_, part)| part).sum()
        });
        Some(ways.collect())
    }

    /// The way of a train through `stops`, by the rules of the game.
    pub(super) fn way_of(
        &self,
        train: usize,
        stops: &[usize],
        dwell_ticks: u64,
    ) -> Result<Route, DispatchRefusal> {
        let owned = match &self.fleet {
            Some(fleet) => fleet.position(train).is_some(),
            None => train == self.player_train_id && self.player_consist.is_some(),
        };
        if !owned {
            return Err(DispatchRefusal::UnknownTrain { train });
        }
        let route = match self.fleet {
            Some(_) => self.over_all(|rails| rails.route(&ring(stops), dwell_ticks)),
            None => self.rails().route(stops, dwell_ticks),
        }?;
        if !self.is_fed(train, &route.way.0) {
            return Err(DispatchRefusal::NoElectricTrack);
        }
        // The original's finder of ways takes no track in a territory the train's
        // company may not run in (`0x004a5280`).
        if let Some(rights) = self.rights().filter(|rights| !rights.everywhere()) {
            let line: Vec<WorldPoint> = route
                .way
                .0
                .points
                .iter()
                .map(|[x, z, _]| [*x, *z])
                .collect();
            // The way's pieces lie otherwise than those of the paths it is made
            // of, which may end half a piece over a border: two in a row count.
            let middles = piece_middles(&line);
            let closed = middles.windows(2).find_map(|pair| {
                rights.lacking(pair[0])?;
                rights.lacking(pair[1])
            });
            if let Some(none) = closed {
                return Err(DispatchRefusal::NoRights(none));
            }
        }
        Ok(route)
    }

    /// Whether there is a wire over all of the way between two stations, there and back.
    pub fn is_wired(&self, stops: [usize; 2]) -> bool {
        if !self.has_wire() {
            return false;
        }
        let route = self.over_all(|rails| rails.route(&ring(&stops), DEFAULT_DWELL_TICKS));
        route.is_ok_and(|route| self.wire_over(&route.way.0))
    }

    /// Whether a train can run over a way: an electric one needs a wire over all of it.
    fn is_fed(&self, train: usize, way: &Path) -> bool {
        !self.takes_a_wire(train) || self.wire_over(way)
    }

    /// Whether a train runs under a wire alone.
    fn takes_a_wire(&self, train: usize) -> bool {
        let consist = match &self.fleet {
            Some(fleet) => fleet.get(train).map(|train| &train.consist),
            None => self.player_consist.as_ref(),
        };
        consist.is_some_and(|consist| {
            let market = self.market();
            market.is_some_and(|market| market.is_electric(&consist.locomotive))
        })
    }

    fn wire_over(&self, way: &Path) -> bool {
        let all = self.with_theirs(&self.network);
        Self::wired_by(all.as_ref().unwrap_or(&self.network), way)
    }

    /// Whether a wire of a network hangs over all of a way: over the whole of each of its
    /// legs, which lie between two points of a path.
    fn wired_by(network: &Network, way: &Path) -> bool {
        let mut wired: HashSet<[Key; 2]> = HashSet::default();
        for (path, points) in network.paths().iter().enumerate() {
            let under = network.wire_over(path);
            if under.is_empty() {
                continue;
            }
            let ends = crate::bridge::vertex_distances(points);
            for (pair, along) in points.windows(2).zip(ends.windows(2)) {
                let whole = |[from, to]: &[f64; 2]| {
                    *from <= along[0] + SAME_LENGTH && along[1] <= *to + SAME_LENGTH
                };
                if under.iter().any(whole) {
                    let [a, b] = [pair[0], pair[1]].map(|[x, z]| key(&[x, z, 0.0]));
                    wired.extend([[a, b], [b, a]]);
                }
            }
        }
        let mut legs = way.points.windows(2);
        legs.all(|pair| wired.contains(&[key(&pair[0]), key(&pair[1])]))
    }

    pub(super) fn add_train(&mut self, consist: Consist, paid: f64) {
        let id = self.player_train_id;
        let pulled = self.new_pulled();
        let month = self.month();
        if let Some(fleet) = &mut self.fleet {
            fleet.trains.push(Owned {
                id,
                consist,
                paid,
                stops: None,
                route: None,
                trip: None,
                stands: None,
                pulled,
                state: State::Standing,
                untried: false,
                moved: 0.0,
                aboard: Aboard::default(),
                choices: CargoChoices::default(),
                least: LeastCars::default(),
                priority: Priority::default(),
                loads_for: None,
                over: Over::default(),
                given: 0.0,
                last: None,
                operating: TrainOperating::default(),
                years: (None, 0.0),
                past: Vec::new(),
                pace: (0.0, month),
                waits: false,
                fame: None,
                mean: Mean::default(),
            });
        }
    }

    /// Puts the trains of a railway that stands as the game begins on its track: each with
    /// its stops, what it has left of water, sand and oil, and where it is on its way.
    /// `stops` are the ids of the railway's buildings. How many have stops that no way of
    /// theirs joins comes back: they wait for others.
    pub(super) fn put_trains(
        &mut self,
        trains: &[crate::standing::Train],
        stops: &[Option<usize>],
    ) -> usize {
        let mut lost = 0;
        self.follow_double();
        let ground = self.over_all(Ground::of);
        let year = self.date().map(|date| date.year as i32);
        for train in trains {
            self.player_train_id += 1;
            let consist = Consist {
                locomotive: train.locomotive.clone(),
                cars: vec![STANDING_CAR.to_string(); train.cars],
            };
            self.add_train(consist, train.paid);
            let id = self.player_train_id;
            let Some(mut fleet) = self.fleet.take() else {
                return lost;
            };
            let owned = fleet.trains.last_mut().expect("just bought");
            owned.stands = train.at;
            owned.priority = train.priority;
            if fleet.version() >= SETS_RECORDS {
                let owned = fleet.trains.last_mut().expect("just bought");
                owned.fame.clone_from(&train.famous);
                // So many ticks as it took at that speed to come so far.
                let a_tick = self
                    .carriage
                    .as_ref()
                    .map_or(0.0, |one| one.a_tick(train.mean));
                if a_tick > 0.0 && train.run > 0.0 {
                    let ticks = (train.run * crate::bridge::PIECE / a_tick).ceil();
                    owned.mean = Mean {
                        sum: train.mean * ticks,
                        ticks: ticks as u32,
                    };
                }
            }
            let owned = fleet.trains.last_mut().expect("just bought");
            if let Some(pulled) = &mut owned.pulled {
                let haul = &mut pulled.haul;
                (haul.bought, haul.water) = (train.bought, train.water);
                (haul.sand, haul.oil) = (train.sand, train.oil);
                haul.trouble = train.trouble;
            }
            if self.saved_calendar.is_some() {
                owned.keep_accounts(&train.books, year);
            }
            let ids: Option<Vec<usize>> = train.stops.iter().map(|stop| stops[*stop]).collect();
            let ids = ids.filter(|ids| !ids.is_empty());
            self.fleet = Some(fleet);
            let Some(ids) = ids else {
                continue;
            };
            let Ok(route) = self.way_of(id, &ids, STANDING_DWELL) else {
                lost += 1;
                continue;
            };
            let Some(mut fleet) = self.fleet.take() else {
                return lost;
            };
            let put = fleet.unloads_unmoved();
            let keeps = fleet.version() >= KEEPS_ITS_GOODS;
            let waits = fleet.version() >= WAITS_FOR_CARS;
            let owned = fleet.trains.last_mut().expect("just bought");
            for (stop, cargo) in ids.iter().zip(&train.cargo) {
                use crate::standing::Cargo;
                let choice = match cargo {
                    Cargo::Any => continue,
                    Cargo::Goods => CargoChoice::Goods,
                    Cargo::Express => CargoChoice::Express,
                    Cargo::Named(name) => CargoChoice::Named(vec![name.clone()]),
                    Cargo::Cars(cars) => CargoChoice::Cars(cars.clone()),
                };
                let carriage = self.carriage.as_ref().filter(|_| self.has_express());
                let known = carriage.and_then(|one| one.know_choice(self.tick, &choice).ok());
                if let Some(choice) = known {
                    owned.choices.at.insert(*stop, choice);
                }
            }
            let extras = ids.iter().zip(&train.extras);
            let extras = extras.filter(|(_, extras)| **extras != Extras::default());
            (owned.choices.extra.at).extend(extras.map(|(stop, extras)| (*stop, *extras)));
            if waits {
                let room = owned.consist.car_count().min(MOST_CARS);
                let told = ids
                    .iter()
                    .zip(&train.least)
                    .filter(|(_, least)| **least > 0);
                let told = told.map(|(stop, least)| (*stop, (*least).min(room)));
                owned.least.at.extend(told);
            }
            let found = on_its_way(&owned.consist, &route, train, keeps);
            // One that is not on its way as this engine lays it begins at its first stop,
            // and its goods are for another unless it was bound for the second.
            let goods = found.is_some() || train.next == Some(1);
            owned.trip = found.or_else(|| self.first_trip(&owned.consist, &route));
            if let (Some(trip), Some(cruise)) =
                (&mut owned.trip, self.speed_of(&owned.consist.locomotive))
            {
                trip.movement.cruise = cruise;
            }
            owned.stops = Some((ids.clone(), STANDING_DWELL));
            owned.route = Some(route);
            if keeps && goods {
                self.keep_goods(owned, train);
            }
            let known = self.saved_calendar.is_none();
            // Those who wait in a save board by the lines there are, so their stations know them.
            if let Some(carriage) = &self.carriage {
                if known || carriage.takes_travellers_over() {
                    carriage.announce(self.tick, &ids, &owned.choices);
                }
            }
            if known {
                // One that was taken over can stand at another stop than its first.
                let stands = owned.trip.as_ref().and_then(|trip| trip.stops.last());
                let at = stands.filter(|_| keeps).map_or(0, |last| last.stop);
                self.load_at(owned, at, put);
            }
            if owned.trip.as_ref().is_some_and(|trip| !trip.dwelling()) {
                self.leave_a_stop(owned);
                owned.state = State::Waiting;
                owned.untried = true;
            }
            self.fleet = Some(fleet);
        }
        self.follow_ways(None, ground.stations());
        lost
    }

    /// Puts what a train that is taken over has in its cars back into them, and lets it
    /// stand no longer than that takes if it stands at a stop.
    fn keep_goods(&self, owned: &mut Owned, train: &crate::standing::Train) {
        let (Some(carriage), Some(trip)) = (&self.carriage, &owned.trip) else {
            return;
        };
        let stops = &trip.schedule.stops;
        let (last, run) = if trip.dwelling() {
            (trip.stops.last().map(|one| one.slot), None)
        } else {
            let last = trip.schedule_progress().0.checked_sub(1);
            (last.map(|last| stops[last].station.slot), Some(train.run))
        };
        let Some(last) = last else {
            return;
        };
        if let (Some(trip), false) = (&mut owned.trip, run.is_none()) {
            trip.movement.speed = carriage.a_tick(train.speed).min(trip.movement.cruise);
        }
        owned.aboard = carriage.taken_over(self.tick, &train.goods, (last, run));
        owned.aboard.extras = train.along;
        self.stand_at_a_stop(owned, None);
    }

    /// Takes over the trains of a company whose railway is the player's now, under the next
    /// numbers. They stand where they stood and run on over their stops, and so do the
    /// player's own, whose track has other numbers since.
    pub(super) fn take_trains(&mut self, theirs: Option<Fleet>) {
        for mut train in theirs.into_iter().flat_map(|fleet| fleet.trains) {
            self.player_train_id += 1;
            train.id = self.player_train_id;
            train.last = None;
            train.operating = TrainOperating::default();
            train.years = (None, 0.0);
            train.past.clear();
            if let Some(fleet) = &mut self.fleet {
                fleet.trains.push(train);
            }
        }
        let ways = self.over_all(|rails| self.laid_on(rails));
        match ways {
            Ok(ways) => self.lay_on(ways),
            Err(_) => {
                self.trains_go_on(None);
            }
        }
        self.set_speeds();
    }

    /// Checks a `ReplaceLocomotive` as [`Session::apply`] would, without applying it: what the
    /// new one costs. The old one brings nothing.
    pub fn check_replace(&self, train: usize, locomotive: &str) -> Result<f64, ReplaceRefusal> {
        let fleet = self.fleet.as_ref().ok_or(ReplaceRefusal::OneTrain)?;
        let owned = fleet.get(train);
        let owned = owned.ok_or(ReplaceRefusal::UnknownTrain { train })?;
        if self.bars_now().replacing {
            return Err(ReplaceRefusal::Barred);
        }
        // `0x004a71d0`, `RT3.lng` 594.
        if owned
            .pulled
            .as_ref()
            .is_some_and(|one| one.haul.trouble.is_some())
        {
            return Err(ReplaceRefusal::BrokenDown { train });
        }
        let price = self.engine_price(locomotive).map_err(ReplaceRefusal::Buy)?;
        let electric = self.market().is_some_and(|all| all.is_electric(locomotive));
        if electric {
            let route = owned.route.as_ref();
            let ways = route.map(|route| &route.way.0).into_iter();
            let trip = owned.trip.as_ref().map(|trip| &trip.movement.path);
            if !ways.chain(trip).all(|way| self.wire_over(way)) {
                return Err(ReplaceRefusal::NoElectricTrack);
            }
        }
        Ok(price)
    }

    /// Puts another locomotive before a train where it is (`0x004aefb0`): new, with all it takes
    /// along, and for its whole price. The train keeps its stops, its cars and what it carries.
    /// What was paid for the old one leaves the books as a loss.
    pub(super) fn replace_locomotive(&mut self, id: usize, locomotive: &str, price: f64) {
        let year = self.present_year();
        let Some(mut fleet) = self.fleet.take() else {
            return;
        };
        if let Some(index) = fleet.position(id) {
            let train = &mut fleet.trains[index];
            let old = std::mem::replace(&mut train.paid, price);
            train.consist.locomotive = locomotive.to_string();
            if let Some(trip) = &mut train.trip {
                trip.consist.locomotive = locomotive.to_string();
            }
            let load = self.load_of(locomotive, &train.aboard);
            if let Some(pulled) = &mut train.pulled {
                pulled.haul.renew(year);
                // One that has not left a stop yet is weighed as it does.
                if let Some(load) = load.filter(|_| pulled.haul.weight > 0.0) {
                    pulled.haul.weight = load.weight();
                    pulled.load = load;
                }
            }
            if self.prices.is_some() {
                self.player.cash -= price;
                self.player.costs += old;
                self.note_line(rt3_kit::companies::Line::MiscCosts, -old);
            }
        }
        self.fleet = Some(fleet);
        self.set_speeds();
    }

    /// A train that a company retires is lost with what was paid for it, a cost of the year that
    /// takes no cash (`0x004acda0`).
    pub(super) fn retire_at_a_loss(&mut self, id: usize) {
        let paid = self.fleet.as_ref().and_then(|fleet| fleet.paid_for(id));
        self.retire_train(id);
        let version = self.money.as_deref().map_or(0, |money| money.version());
        if version >= crate::money::RETIRED_VERSION && self.prices.is_some() {
            let paid = paid.unwrap_or(0.0);
            self.player.costs += paid;
            self.note_line(rt3_kit::companies::Line::MiscCosts, -paid);
        }
    }

    pub(super) fn retire_train(&mut self, id: usize) {
        if let Some(fleet) = &mut self.fleet {
            fleet.trains.retain(|train| train.id != id);
        }
    }

    /// Sends a train of several over its new stops: from where it is, if that
    /// hangs together with them, else from the first. What it carries is lost.
    pub(super) fn send_train(&mut self, id: usize, stops: &[usize], dwell: u64, route: Route) {
        let ground = self.ground();
        self.send_train_over(&ground, id, (stops, dwell), route);
    }

    /// The track with that of others which their trains may run on.
    fn ground(&self) -> Ground {
        Ground {
            twins: self.fleet.as_ref().is_some_and(Fleet::over_twins),
            ..self.over_all(Ground::of)
        }
    }

    fn send_train_over(
        &mut self,
        ground: &Ground,
        id: usize,
        (stops, dwell): (&[usize], u64),
        route: Route,
    ) {
        let Some(mut fleet) = self.fleet.take() else {
            return;
        };
        let (slack, put) = (fleet.slack(), fleet.unloads_unmoved());
        let weighed = fleet.version() >= WEIGHED_AGAIN;
        if let Some(index) = fleet.position(id) {
            let train = &mut fleet.trains[index];
            let on = train
                .trip
                .as_ref()
                .and_then(|trip| run_on(ground, trip, train.moved, &route, Some(0), slack));
            let on = on.or_else(|| {
                let at = train.stands.filter(|_| self.drives_to_its_first_stop())?;
                let mut trip = from_where_it_stands(ground, &train.consist, at, &route)?;
                if let Some(cruise) = self.speed_of(&train.consist.locomotive) {
                    trip.movement.cruise = cruise;
                }
                Some(trip)
            });
            if on.is_none() {
                (train.state, train.moved) = (State::Standing, 0.0);
            }
            train.trip = on.or_else(|| self.first_trip(&train.consist, &route));
            train.aboard = Aboard::default();
            train.given = 0.0;
            train.stops = Some((stops.to_vec(), dwell));
            train.route = Some(route);
            // A station that is left out takes its own choice with it.
            let kept = |station: &usize, _: &mut usize| stops.contains(station);
            train.least.at.retain(kept);
            train.choices.most.at.retain(kept);
            let extra = &mut train.choices.extra.at;
            extra.retain(|station, _| stops.contains(station));
            train
                .choices
                .at
                .retain(|station, _| stops.contains(station));
            if let Some(carriage) = &self.carriage {
                carriage.announce(self.tick, stops, &train.choices);
            }
            self.load_first(train, put);
            // Its goods are gone, and it leaves no stop where it would be weighed.
            if weighed && train.trip.as_ref().is_some_and(|trip| !trip.dwelling()) {
                self.leave_a_stop(train);
            }
        }
        self.fleet = Some(fleet);
        self.follow_ways(Some(id), ground.stations());
    }

    /// The stop a train goes to, or goes to next from where it stands, by its place among those
    /// it was given; `None` for one without a way.
    pub fn bound_for(&self, train: usize) -> Option<usize> {
        let train = self.fleet.as_ref()?.get(train)?;
        let (stops, _) = train.stops.as_ref()?;
        let (next, _) = train.trip.as_ref()?.schedule_progress();
        Some(next % stops.len().max(1))
    }

    /// Checks a `HeadFor` as [`Session::apply`] would, without applying it.
    pub fn check_head_for(&self, train: usize, stop: usize) -> Result<(), HeadRefusal> {
        self.new_heading(train, stop).map(|_| ())
    }

    /// Sends a train at once to another of its stops, from where it is and turning there if it
    /// has to (`0x00514aa0`, `0x004b2f00`; `docs/evidence/send-a-train-v1.md`).
    pub(super) fn head_for(&mut self, train: usize, stop: usize) -> Result<(), HeadRefusal> {
        let trip = self.new_heading(train, stop)?;
        let to = trip.schedule.stops[trip.schedule_progress().0].station.slot;
        let Some(mut fleet) = self.fleet.take() else {
            return Err(HeadRefusal::OneTrain);
        };
        if let Some(index) = fleet.position(train) {
            let train = &mut fleet.trains[index];
            train.trip = Some(trip);
            if let Some(carriage) = &self.carriage {
                carriage.send_elsewhere(self.tick, &mut train.aboard, to);
            }
            self.leave_a_stop(train);
        }
        self.fleet = Some(fleet);
        self.follow_ways(Some(train), self.ground().stations());
        Ok(())
    }

    /// The trip of a train that is sent to another of its stops.
    fn new_heading(&self, id: usize, stop: usize) -> Result<Train, HeadRefusal> {
        let fleet = self.fleet.as_ref().ok_or(HeadRefusal::OneTrain)?;
        let index = fleet.position(id);
        let index = index.ok_or(HeadRefusal::UnknownTrain { train: id })?;
        let train = &fleet.trains[index];
        let known = train.stops.as_ref().zip(train.route.as_ref());
        let ((stops, _), route) = known.ok_or(HeadRefusal::NoStops)?;
        let trip = train.trip.as_ref().ok_or(HeadRefusal::NoStops)?;
        let count = stops.len();
        if stop >= count {
            return Err(HeadRefusal::UnknownStop { stop, count });
        }
        let (next, _) = trip.schedule_progress();
        if next % count == stop {
            return Err(HeadRefusal::BoundForIt);
        }
        if trip.dwelling() && (next - 1) % count == stop {
            return Err(HeadRefusal::StandsThere);
        }
        // The first is the ring's last, after which it goes round again.
        let ring = route.way.1.stops.len();
        let to = if stop == 0 && ring > count {
            count
        } else {
            stop
        };
        let slack = fleet.slack();
        let ground = self.ground();
        let sent = run_on(&ground, trip, train.moved, route, Some(to), slack);
        let sent = sent.filter(|trip| self.is_fed(id, &trip.movement.path));
        sent.ok_or(HeadRefusal::NoWay)
    }

    /// A trip of a train that is set on its first stop.
    fn first_trip(&self, consist: &Consist, route: &Route) -> Option<Train> {
        let (path, schedule) = &route.way;
        let mut trip = Train::new(consist.clone(), schedule.clone(), path.clone())?;
        if let Some(cruise) = self.speed_of(&consist.locomotive) {
            trip.movement.cruise = cruise;
        }
        Some(trip)
    }

    /// Whether a train without stops goes to the first it is given from where it stands, and
    /// does not begin there. So far where the map's cargo is made once, before the game: there
    /// the trains that stand are all there is.
    fn drives_to_its_first_stop(&self) -> bool {
        self.freight().is_some_and(|freight| freight.is_made_once())
    }

    /// Loads a train that begins a trip at its first stop, where it has put down so many
    /// loads, if it came there.
    fn load_first(&mut self, train: &mut Owned, unloaded: Option<f64>) {
        self.load_at(train, 0, unloaded);
    }

    /// The same at another of its stops.
    fn load_at(&mut self, train: &mut Owned, at: usize, unloaded: Option<f64>) {
        let Some(trip) = train.trip.as_ref().filter(|trip| !trip.stops.is_empty()) else {
            return;
        };
        let choices = &train.choices;
        train.aboard.famous = train.fame.is_some();
        self.with_aboard(&mut train.aboard, |session| {
            session.load_goods(trip, at, false, choices)
        });
        self.stand_at_a_stop(train, unloaded);
    }

    /// Lets a train that has come to a stop stand there as long as the work takes, in a
    /// game where locomotives differ in pull.
    fn stand_at_a_stop(&self, train: &mut Owned, unloaded: Option<f64>) {
        let lacks = train.lacks_cars();
        let (Some(pulled), Some(trip)) = (&mut train.pulled, &mut train.trip) else {
            return;
        };
        if !trip.dwelling() {
            return;
        }
        let cars = self.carriage.as_ref();
        let cars = cars.map_or(0, |carriage| carriage.cars_of(&train.aboard).count());
        let told = trip.schedule_progress().1;
        // One of another company that begins its way is only then told to wait for a car.
        let stays = train.waits || self.guests_wait() && trip.stops.len() == 1 || lacks;
        train.loads_for = self.ticks_to_load(unloaded, cars);
        match self.stand(&mut pulled.haul, unloaded, cars, told) {
            0 if !stays => {
                trip.go_on();
                self.leave_a_stop(train);
            }
            ticks => trip.stand_for(ticks),
        }
    }

    /// Whether other companies' trains wait for a car at their first stop (rule D of
    /// `docs/evidence/rules-106-v1.md`).
    pub(super) fn guests_wait(&self) -> bool {
        self.guest.is_some() && self.community() >= Some(3)
    }

    /// From now on a train of another company waits so, if any does.
    pub(super) fn let_it_wait(&mut self, id: usize) {
        let waits = self.guests_wait();
        if let Some(fleet) = &mut self.fleet {
            if let Some(index) = fleet.position(id) {
                fleet.trains[index].waits = waits;
            }
        }
    }

    /// A train that would leave a stop now with fewer cars than it is to have looks again for
    /// cargo, as the original does all the while it stands there, for as long as it takes
    /// (`0x004aee44`, `0x004ac6d0`). It stands on, or as long as the cars it found take.
    fn wait_for_cars(&mut self, train: &mut Owned, put: Option<f64>) {
        let leaves = |trip: &&Train| trip.schedule_progress().1 == 1;
        let Some(trip) = train.trip.as_ref().filter(leaves) else {
            return;
        };
        if !train.lacks_cars() {
            return;
        }
        let had = train.aboard.car_count();
        let (choices, at) = (&train.choices, trip.schedule_progress().0 - 1);
        self.with_aboard(&mut train.aboard, |session| {
            session.load_goods(trip, at, true, choices)
        });
        let has = train.aboard.car_count();
        if had == 0 && has > 0 {
            self.stand_at_a_stop(train, put);
        } else if let Some(trip) = train.trip.as_mut().filter(|_| has > had) {
            train.loads_for = Some(u64::MAX);
            trip.stand_for(self.ticks_for_more(had, has).max(2));
        } else if let Some(trip) = &mut train.trip {
            train.loads_for = None;
            // This tick, and then it looks again.
            trip.stand_for(2);
        }
    }

    /// Does something with one train's cargo in the freight's hands.
    fn with_aboard(&mut self, aboard: &mut Aboard, work: impl FnOnce(&mut Session)) {
        if let Some(carriage) = &mut self.carriage {
            carriage.exchange(aboard);
        }
        work(self);
        if let Some(carriage) = &mut self.carriage {
            carriage.exchange(aboard);
        }
    }

    /// Runs the trains for a tick, and does the work of the stops they came to.
    pub(super) fn step_fleet(&mut self) {
        let Some(mut fleet) = self.fleet.take() else {
            return;
        };
        let before: HashMap<usize, (usize, usize)> = fleet
            .trains
            .iter()
            .filter_map(|train| Some((train.id, calls(train.trip.as_ref()?))))
            .collect();
        let put = fleet.unloads_unmoved();
        for train in &mut fleet.trains {
            self.wait_for_cars(train, put);
        }
        let (carriage, tick) = (self.carriage.as_deref(), self.tick);
        let rule = self.rule();
        fleet.run(
            &|aboard| carriage.map_or(0.0, |carriage| carriage.worth(aboard, tick)),
            rule.as_ref(),
            &self.line_of_others(&fleet),
        );
        let month = self.month();
        let records = fleet.version >= SETS_RECORDS && rule.is_some();
        if records && fleet.record.is_none() {
            fleet.record = Some(self.first_record());
        }
        if let Some(rule) = rule.as_ref().filter(|_| records) {
            for train in &mut fleet.trains {
                let trip = train.trip.as_ref();
                let on_the_way = trip.is_some_and(|trip| !trip.dwelling() && !trip.finished());
                // The tick in which it arrives is not a whole one.
                if train.moved > 0.0 && on_the_way {
                    train.mean.add(rule.mph(train.moved));
                }
            }
        }
        for train in &mut fleet.trains {
            fleet.passed.count(train, month);
            train.end_month(month, rule.as_ref());
        }
        let (week_ends, by_the_week) = (self.week_ends(), fleet.by_the_week());
        // Another company's trains look for the best way on.
        let bound = self.guest.is_some().then(|| fleet.bound().0);
        if let Some(rule) = rule {
            let after = wear(
                &mut fleet,
                &rule,
                (self.draws(), self.trains_break_down()),
                week_ends && !by_the_week,
                self.prices.is_some(),
            );
            self.take_wear(&mut fleet, after);
        }
        if self.shared_track {
            for train in &mut fleet.trains {
                if let Some(trip) = train.trip.as_ref().filter(|_| train.moved > 0.0) {
                    let head = trip.movement.distance;
                    let way = (head - train.moved, head);
                    train.over.add(&trip.movement.path, way, &fleet.theirs);
                }
            }
        }
        if self.seeding.is_some() {
            for train in &fleet.trains {
                let Some(trip) = train.trip.as_ref() else {
                    continue;
                };
                if let Some(stop) = trip.stops.last() {
                    self.visit_station(stop.slot);
                }
                if train.moved > 0.0 {
                    let carriage = self.carriage.as_deref();
                    let cars = carriage.map_or(0, |one| one.cars_of(&train.aboard).count());
                    let seeders = self.seeders(cars + train.aboard.extras.count());
                    let head = trip.movement.distance;
                    self.sow_along(&trip.movement.path, [head - train.moved, head], seeders);
                }
            }
        }
        let mut owed: Vec<(u32, f64)> = Vec::new();
        for train in &mut fleet.trains {
            let before = before.get(&train.id).copied();
            let (Some(trip), Some(before)) = (train.trip.take(), before) else {
                continue;
            };
            let mut aboard = std::mem::take(&mut train.aboard);
            if calls(&trip).0 != before.0 {
                let mean = std::mem::take(&mut train.mean).speed();
                let known = mean.zip(fleet.record).filter(|_| train.fame.is_none());
                let fame = known.and_then(|known| self.new_fame(train.id, known, &aboard, &trip));
                if let Some(fame) = fame {
                    fleet.record = Some(fame.speed);
                    train.fame = Some(fame.name.clone());
                    fleet.fames.push(fame);
                }
            }
            aboard.famous = train.fame.is_some();
            if let Some(carriage) = &self.carriage {
                let speed = week_ends.then_some(trip.movement.speed);
                carriage.move_on(&mut aboard, self.tick, train.moved, speed);
            }
            let mut receipt = None;
            let brought = self.carriage.as_ref();
            let brought = brought.map_or(0.0, |carriage| carriage.loads_of(&aboard));
            self.with_aboard(&mut aboard, |session| {
                let arrives = calls(&trip).0 != before.0;
                let over = if arrives {
                    std::mem::take(&mut train.over)
                } else {
                    Over::default()
                };
                let theirs = over.parts().map(|(_, part)| part).fold(0.0, |a, b| a + b);
                let [mut paid, whole] = session.work_stops(&trip, before, &train.choices, theirs);
                owed.extend(over.parts().map(|(company, part)| (company, whole * part)));
                train.given += whole * theirs;
                train.operating.revenue += paid;
                let arrived = arrives && session.guest.is_none();
                if let Some(stop) = trip.stops.last().filter(|_| arrived) {
                    if session.carriage.is_none() && trip.finished() {
                        paid = session.declared_fare(&trip);
                    }
                    session.note_arrival(train.id, stop.slot, paid);
                }
                if trip.finished() {
                    let cargo = session.carriage.as_mut().map(|carriage| carriage.settle());
                    receipt = session.settle_trip(true, train.id, &trip, cargo);
                    let given = std::mem::take(&mut train.given);
                    if let Some(receipt) = receipt.as_mut().filter(|_| given != 0.0) {
                        receipt.without(given);
                    }
                }
            });
            train.aboard = aboard;
            if !trip.finished() {
                let now = calls(&trip);
                train.trip = Some(trip);
                if now.0 != before.0 {
                    self.stand_at_a_stop(train, Some(brought));
                }
                if now.1 != before.1 {
                    self.leave_a_stop(train);
                }
                continue;
            }
            if let Some(receipt) = receipt {
                if self.carriage.is_none() {
                    train.operating.revenue += receipt.fare;
                }
                train.operating.fuel += receipt.tick_cost + receipt.distance_cost;
                train.last = Some(receipt.clone());
                self.keep_receipt(receipt);
            }
            if let Some(bound) = &bound {
                let stops = trip.schedule.stops.last().map(|stop| stop.station.slot);
                let next = stops.and_then(|here| self.another_way(here, &train.consist, bound));
                if let Some((stops, route)) = next {
                    train.waits = self.guests_wait();
                    train.stops = Some((stops, STANDING_DWELL));
                    train.route = Some(route);
                    train.choices = CargoChoices::default();
                    train.least = LeastCars::default();
                }
            }
            // It begins again at once, where it stands.
            if let Some(route) = &train.route {
                let again = begin_again(&trip, train.moved, route);
                if again.is_none() {
                    train.moved = 0.0;
                }
                train.trip = again.or_else(|| self.first_trip(&train.consist, route));
            }
            self.load_first(train, Some(brought));
            if let (Some(pulled), Some(trip)) = (&mut train.pulled, &train.trip) {
                if let Some(way) = self.under(&trip.movement.path) {
                    pulled.way = way;
                }
            }
        }
        self.fleet = Some(fleet);
        for (company, sum) in owed {
            self.pay_owner(company, sum);
        }
    }

    /// A train goes on from a stop: what it weighs is settled.
    fn leave_a_stop(&self, train: &mut Owned) {
        let load = self.load_of(&train.consist.locomotive, &train.aboard);
        if let (Some(pulled), Some(load)) = (&mut train.pulled, load) {
            pulled.haul.weight = load.weight();
            pulled.haul.leaves();
            pulled.load = load;
        }
    }

    /// Whether the trains are billed as each week ends, by themselves.
    pub(super) fn bills_by_the_week(&self) -> bool {
        self.fleet.as_ref().is_some_and(Fleet::by_the_week)
    }

    /// Bills each train of the company for the week that has ended: the fuel for the track it
    /// ran, and a 48th of its year's upkeep (`0x004aead0`). The original does it after the
    /// date has turned and a new month's other charges are paid (`0x0040a910`), so that the
    /// last week of a year is in the next one's books, at the train's next age.
    pub(super) fn bill_trains(&mut self) {
        let Some(prices) = self.prices.as_ref().filter(|_| self.bills_by_the_week()) else {
            return;
        };
        let upkeep: Vec<f64> = (self.trains().iter())
            .map(|train| self.locomotive_upkeep(prices, train).unwrap_or_default() / WEEKS_A_YEAR)
            .collect();
        let Some(mut fleet) = self.fleet.take() else {
            return;
        };
        let rule = self.rule();
        let mut fuel = 0.0;
        for (train, upkeep) in fleet.trains.iter_mut().zip(&upkeep) {
            train.operating.upkeep += upkeep;
            let (Some(pulled), Some(rule)) = (&mut train.pulled, &rule) else {
                continue;
            };
            let bought = pulled.haul.bought;
            if let Some(puller) = rule.puller(&train.consist.locomotive, bought) {
                let burnt = pulled.haul.bill(&puller);
                train.operating.fuel += burnt;
                fuel += burnt;
            }
        }
        self.fleet = Some(fleet);
        self.pay_bill(Line::Fuel, fuel);
        self.pay_bill(Line::TrainMaintenance, upkeep.iter().sum());
    }

    /// Takes what a tick's running did to the trains: pays their fuel, and tells of those
    /// that broke down. A train that crashed is gone, as if it were retired.
    fn take_wear(&mut self, fleet: &mut Fleet, wear: Wear) {
        self.keep_draws(wear.draws);
        self.pay_bill(Line::Fuel, wear.fuel);
        for (train, crash, locomotive) in &wear.mishaps {
            self.note_mishap(*train, *crash, locomotive);
        }
        fleet.trains.retain(|train| !wear.gone.contains(&train.id));
    }

    /// The trains' ways over other track than they were found on: each with its
    /// new route and trip, or the first whose way does not hold.
    fn laid_on(&self, rails: &Rails) -> Result<Ways, usize> {
        self.laid_over(rails, false)
    }

    /// The same. For an undo a way is looked for over the points that share a place by any
    /// rules but the first, and a train that has track under it but could go on only by turning
    /// is not lost: it is sent anew. A build looks for it there since the tenth.
    fn laid_over(&self, rails: &Rails, undone: bool) -> Result<Ways, usize> {
        // By the first rules a train could lose its way, and that kept an undo back.
        let undone = undone && self.fleet.as_ref().is_some_and(|fleet| fleet.version >= 2);
        let ground = Ground {
            twins: undone || self.fleet.as_ref().is_some_and(Fleet::over_twins),
            ..Ground::of(rails)
        };
        let stations = ground.stations();
        let Some(fleet) = &self.fleet else {
            return Ok(Ways {
                stations,
                ..Ways::default()
            });
        };
        let mut anew = Vec::new();
        let mut on = |train: &Owned| {
            let (Some((stops, dwell)), Some(trip)) = (&train.stops, &train.trip) else {
                return Ok(None);
            };
            let found = (ground.chains.as_slice(), ground.places.as_slice());
            let way = |chain, from, to| ground.way(chain, from, to);
            let route = rails.route_on(found, &way, &ring(stops), *dwell);
            let route = route.map_err(|_| train.id)?;
            let slack = fleet.slack();
            match run_on(&ground, trip, train.moved, &route, None, slack) {
                Some(trip) => Ok(Some((route, trip))),
                None if undone && has_track(&ground, trip, train.moved, slack) => {
                    anew.push(train.id);
                    Ok(None)
                }
                None => Err(train.id),
            }
        };
        let ways: Result<Vec<_>, usize> = fleet.trains.iter().map(&mut on).collect();
        Ok(Ways {
            ways: ways?,
            stations,
            anew,
        })
    }

    fn lay_on(&mut self, found: Ways) {
        let Ways { ways, stations, .. } = found;
        let trains = self.fleet.iter_mut().flat_map(|fleet| &mut fleet.trains);
        for (train, way) in trains.zip(ways) {
            if let Some((route, trip)) = way {
                (train.route, train.trip) = (Some(route), Some(trip));
            }
        }
        self.follow_double();
        self.follow_ways(None, stations);
    }

    /// Where a way has two tracks between two distances along it, for a view that draws a
    /// train on its own.
    pub fn two_tracks_on(&self, way: &Path, from: f64, to: f64) -> Vec<[f64; 2]> {
        let fleet = self.fleet.as_ref();
        fleet.map_or_else(Vec::new, |fleet| fleet.two_tracks_on(way, from, to))
    }

    /// Notes where double track lies: a station or a branch cuts a stretch of it in two.
    pub(super) fn follow_double(&mut self) {
        if self.fleet.is_none() {
            return;
        }
        let mut double = Double::default();
        let all = self.with_theirs(&self.network);
        let network = all.as_ref().unwrap_or(&self.network);
        if network.has_double() {
            for path in 0..network.paths().len() {
                let two = network.double_track(path);
                if two.is_empty() {
                    continue;
                }
                let points = &network.paths()[path];
                let ends = crate::bridge::vertex_distances(points);
                for (pair, along) in points.windows(2).zip(ends.windows(2)) {
                    let long = along[1] - along[0];
                    let own = two.iter().filter_map(|[from, to]| {
                        let low = from - along[0];
                        let high = to - along[0];
                        // A sum of the same lengths may differ a little.
                        let low = if low < SAME_PLACE { 0.0 } else { low };
                        let high = if high > long - SAME_PLACE {
                            f64::INFINITY
                        } else {
                            high
                        };
                        (low < long && high > 0.0).then_some((low, high))
                    });
                    let mut own: Vec<(f64, f64)> = own.collect();
                    if own.is_empty() {
                        continue;
                    }
                    let [a, b] = [pair[0], pair[1]].map(|[x, z]| key(&[x, z, 0.0]));
                    if a <= b {
                        double.insert([a, b], own);
                    } else {
                        // From the other end.
                        let turned = |(low, high): &(f64, f64)| {
                            let to = if *low == 0.0 {
                                f64::INFINITY
                            } else {
                                long - low
                            };
                            ((long - high).max(0.0), to)
                        };
                        own = own.iter().rev().map(turned).collect();
                        double.insert([b, a], own);
                    }
                }
            }
        }
        let theirs = all.map(|_| self.legs_of_others()).unwrap_or_default();
        if let Some(fleet) = &mut self.fleet {
            (fleet.double, fleet.theirs) = (double, theirs);
        }
    }

    /// Finds the trains' ways again after something was built. Nothing a train
    /// runs on is ever built away, so every way should hold; a train whose way
    /// did not would be set on its first stop, without its goods.
    pub(super) fn trains_run_on(&mut self) {
        for _ in 0..=self.consists().len() {
            let lost = match self.over_all(|rails| self.laid_on(rails)) {
                Ok(ways) => return self.lay_on(ways),
                Err(train) => train,
            };
            let Some(fleet) = &mut self.fleet else {
                return;
            };
            // Before the tenth rules it could, where two points of the track lie on one place, and
            // a game that is kept under those does.
            debug_assert!(fleet.version < 10, "train {lost} lost its way to a build");
            let index = fleet.position(lost).expect("a train of the company");
            fleet.trains[index].trip = None;
            let Some((stops, dwell)) = fleet.trains[index].stops.clone() else {
                return;
            };
            if let Ok(route) = self.way_of(lost, &stops, dwell) {
                self.send_train(lost, &stops, dwell, route);
            }
        }
    }

    /// Finds the trains' ways again after something was taken down, `gone` a station
    /// among it: what becomes of those that do not just run on. The ways of the others
    /// hold.
    pub(super) fn trains_go_on(&mut self, gone: Option<usize>) -> Vec<(usize, Fate)> {
        if self.fleet.is_none() {
            return self.one_train_goes_on(gone);
        }
        self.trains_go_on_without(&gone.into_iter().collect())
    }

    /// The same of several stations at once, in a game with several trains.
    pub(super) fn trains_go_on_without(&mut self, gone: &BTreeSet<usize>) -> Vec<(usize, Fate)> {
        let trains = self.trains().into_iter().map(|train| train.id);
        let trains: Vec<usize> = trains.collect();
        let mut fates = Vec::new();
        for id in trains {
            let fate = self.goes_on(id, gone);
            if fate != Fate::RunsOn {
                fates.push((id, fate));
            }
        }
        self.follow_double();
        let stations = self.over_all(Ground::of).stations();
        self.follow_ways(None, stations);
        fates
    }

    fn goes_on(&mut self, id: usize, gone: &BTreeSet<usize>) -> Fate {
        let owned = self.fleet.as_ref().and_then(|fleet| fleet.get(id));
        let Some((mut stops, dwell)) = owned.and_then(|train| train.stops.clone()) else {
            return Fate::RunsOn;
        };
        let all = stops.len();
        stops.retain(|stop| !gone.contains(stop));
        // Two calls in a row at one station are one.
        stops.dedup();
        let whole = stops.len() == all;
        let route = self.way_of(id, &stops, dwell);
        let Some(mut fleet) = self.fleet.take() else {
            return Fate::RunsOn;
        };
        let (slack, twins) = (fleet.slack(), fleet.over_twins());
        let index = fleet.position(id).expect("a train of the company");
        let train = &mut fleet.trains[index];
        let Ok(route) = route else {
            let head = train.trip.as_ref().map(|trip| trip.movement.position().1);
            train.stands = head.map(|[x, z, _]| [x, z]).or(train.stands);
            (train.stops, train.route, train.trip) = (None, None, None);
            (train.state, train.moved) = (State::Standing, 0.0);
            train.aboard = Aboard::default();
            train.choices.at.clear();
            train.choices.most.at.clear();
            train.choices.extra.at.clear();
            train.least.at.clear();
            self.fleet = Some(fleet);
            return Fate::Waits;
        };
        let on = train.trip.as_ref().filter(|_| whole).and_then(|trip| {
            let ground = Ground {
                twins,
                ..self.over_all(Ground::of)
            };
            run_on(&ground, trip, train.moved, &route, None, slack)
        });
        if let Some(trip) = on {
            (train.route, train.trip) = (Some(route), Some(trip));
            self.fleet = Some(fleet);
            return Fate::RunsOn;
        }
        self.fleet = Some(fleet);
        self.send_train(id, &stops, dwell, route);
        Fate::StartsAgain
    }

    /// The same of the one train of an older game. Its way comes back with no undo.
    fn one_train_goes_on(&mut self, gone: Option<usize>) -> Vec<(usize, Fate)> {
        let Some(stops) = self.player_stops.clone() else {
            return Vec::new();
        };
        let (id, dwell) = (self.player_train_id, 0);
        let holds = !stops.iter().any(|stop| Some(*stop) == gone)
            && self.dispatch(id, &stops, dwell).is_ok_and(|(fresh, _)| {
                let same = |(path, _): &(Path, Schedule)| path.points == fresh.points;
                self.player_route.as_ref().is_some_and(same)
            });
        if holds {
            self.relabel_kept_route();
            return Vec::new();
        }
        (self.player_route, self.player_train) = (None, None);
        self.player_stops = None;
        self.set_goods_aside();
        vec![(id, Fate::Waits)]
    }

    /// The trains' ways without the last thing built, or the train that needs it.
    pub(super) fn ways_without_last(&self) -> Result<Ways, UndoRefusal> {
        let network = self.network.without_last();
        let network = network.ok_or(UndoRefusal::NothingToRemove)?;
        let network = self.with_theirs(&network).unwrap_or(network);
        let gone = self.network.last_station();
        let stations: Vec<BuiltStation> = (self.stations.iter())
            .filter(|station| Some(station.id) != gone)
            .chain(self.stations_of_hosts())
            .cloned()
            .collect();
        let rails = Rails {
            chain: &self.chain,
            network: &network,
            attachments: &self.attachments,
            stations: &stations,
        };
        let ways = self
            .laid_over(&rails, true)
            .map_err(|train| UndoRefusal::TrainOnTrack { train })?;
        // One under a wire keeps it.
        if self.network.ends_with_a_second() {
            let trains = self.trains().into_iter();
            let mut run = trains.filter(|train| self.takes_a_wire(train.id));
            let bare = run.find(|train| {
                let way = train.route.map(|(way, _)| way);
                way.is_some_and(|way| !Self::wired_by(&network, way))
            });
            if let Some(train) = bare {
                return Err(UndoRefusal::TrainOnTrack { train: train.id });
            }
        }
        Ok(ways)
    }

    pub(super) fn take_ways(&mut self, mut ways: Ways) {
        let anew = std::mem::take(&mut ways.anew);
        self.lay_on(ways);
        for id in anew {
            let owned = self.fleet.as_ref().and_then(|fleet| fleet.get(id));
            let Some((stops, dwell)) = owned.and_then(|train| train.stops.clone()) else {
                continue;
            };
            if let Ok(route) = self.way_of(id, &stops, dwell) {
                let ground = Ground {
                    twins: true,
                    ..self.over_all(Ground::of)
                };
                self.send_train_over(&ground, id, (&stops, dwell), route);
            }
        }
    }

    /// The trains' state in the digest's text.
    pub(super) fn write_fleet(&self, out: &mut String) {
        if let Some(fleet) = &self.fleet {
            fleet.write(out, self.trade.is_some());
        }
    }

    /// The way a train of another company takes next from a station where it has made a
    /// round: to the station that promises most and back. `None` where it stays with its
    /// own, as one on wires does (`0x00409770`).
    fn another_way(
        &self,
        here: usize,
        consist: &Consist,
        bound: &BTreeMap<usize, usize>,
    ) -> Option<(Vec<usize>, Route)> {
        let market = self.market();
        if market.is_some_and(|market| market.is_electric(&consist.locomotive)) {
            return None;
        }
        let stops = vec![here, self.next_stop_for(here, bound)?];
        let route = self.rails().route(&ring(&stops), STANDING_DWELL).ok()?;
        Some((stops, route))
    }
}

impl Fleet {
    /// Where a way has two tracks ([`Session::two_tracks_on`]).
    pub(super) fn two_tracks_on(&self, way: &Path, from: f64, to: f64) -> Vec<[f64; 2]> {
        if self.double.is_empty() {
            return Vec::new();
        }
        let along = &way.cumulative;
        let first = along.partition_point(|at| *at <= from).saturating_sub(1);
        let mut found: Vec<[f64; 2]> = Vec::new();
        for leg in first..along.len().saturating_sub(1) {
            let (start, end) = (along[leg], along[leg + 1]);
            if start >= to {
                break;
            }
            let ends = [key(&way.points[leg]), key(&way.points[leg + 1])];
            let onward = ends[0] <= ends[1];
            let ends = if onward { ends } else { [ends[1], ends[0]] };
            let two = self.double.get(&ends).map_or(&[][..], Vec::as_slice);
            let own = two.iter().map(|(low, high)| match onward {
                true => [start + low, (start + high).min(end)],
                false => [(end - high).max(start), end - low],
            });
            let mut own: Vec<[f64; 2]> = own.collect();
            own.sort_by(|a, b| a[0].total_cmp(&b[0]));
            for one in own {
                match found.last_mut() {
                    Some(last) if one[0] <= last[1] + 1e-3 => last[1] = one[1],
                    _ => found.push(one),
                }
            }
        }
        found
    }

    /// Their state as text. In a game with a market it says what each cost.
    pub(super) fn write(&self, out: &mut String, priced: bool) {
        writeln!(out, "trains {}", self.trains.len()).unwrap();
        if let Some(record) = self.record {
            writeln!(out, "record {:x}", record.to_bits()).unwrap();
        }
        for train in &self.trains {
            write!(
                out,
                "owned {} {}",
                train.id,
                escape(&train.consist.locomotive)
            )
            .unwrap();
            write!(out, " {}", train.consist.cars.len()).unwrap();
            for car in &train.consist.cars {
                write!(out, " {}", escape(car)).unwrap();
            }
            if let Some((stops, dwell)) = &train.stops {
                write!(out, " stops {}", stops.len()).unwrap();
                for stop in stops {
                    write!(out, " {stop}").unwrap();
                }
                write!(out, " {dwell}").unwrap();
            }
            let most = &train.choices.most;
            if train.choices.all != CargoChoice::default() || !train.choices.at.is_empty() {
                write!(out, " takes {}", choice_text(&train.choices.all)).unwrap();
                for (station, choice) in &train.choices.at {
                    write!(out, " at {station} {}", choice_text(choice)).unwrap();
                }
            }
            if *most != MostCars::default() {
                write!(out, " most").unwrap();
                if let Some(cars) = most.all {
                    write!(out, " {cars}").unwrap();
                }
                for (station, cars) in &most.at {
                    write!(out, " at {station} {cars}").unwrap();
                }
            }
            let extra = &train.choices.extra;
            if *extra != ExtraCars::default() {
                write!(out, " extra {}", extra.all.text()).unwrap();
                for (station, extras) in &extra.at {
                    write!(out, " at {station} {}", extras.text()).unwrap();
                }
            }
            if train.least != LeastCars::default() {
                write!(out, " least {}", train.least.all).unwrap();
                for (station, cars) in &train.least.at {
                    write!(out, " at {station} {cars}").unwrap();
                }
            }
            if train.priority != Priority::default() {
                write!(out, " priority {}", train.priority.word()).unwrap();
            }
            if priced {
                write!(out, " paid {:x}", train.paid.to_bits()).unwrap();
            }
            if train.over != Over::default() {
                write!(out, " over {:x}", train.over.all.to_bits()).unwrap();
                for (company, way) in &train.over.theirs {
                    write!(out, " {company} {:x}", way.to_bits()).unwrap();
                }
            }
            if train.waits {
                write!(out, " waits").unwrap();
            }
            if let Some(name) = &train.fame {
                write!(out, " famous {}", escape(name)).unwrap();
            }
            if train.mean != Mean::default() {
                let Mean { sum, ticks } = train.mean;
                write!(out, " mean {:x} {ticks}", sum.to_bits()).unwrap();
            }
            writeln!(out, " {:?}", train.state).unwrap();
            write_trip(out, &format!("{}", train.id), train.trip.as_ref());
            writeln!(out, "aboard {}{}", train.id, train.aboard.canonical()).unwrap();
            if let Some(pulled) = &train.pulled {
                writeln!(out, "{}", pulled.haul.canonical()).unwrap();
            }
        }
    }
}

/// The ways [`Session::ways_without_last`] found.
#[derive(Default)]
pub(super) struct Ways {
    /// Each train's, if it has one.
    ways: Vec<Option<(Route, Train)>>,
    stations: HashSet<Key>,
    /// The trains that are sent anew, for there is no way on but by turning.
    anew: Vec<usize>,
}
