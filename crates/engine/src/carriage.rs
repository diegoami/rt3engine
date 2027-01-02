//! What the player's train carries, in a game that runs the freight model
//! (`docs/evidence/train-cargo-v1.md`, #381).
//!
//! At a stop the train takes on, car by car, the cargo that gains most by going
//! to the next one, and at the next one it is paid the gain and leaves the goods.
//! The rules are the executable's; the addresses beside them are its functions.
//!
//! **The clock.** A month of the freight model has 28 days of four quarters, one
//! of the session some number of ticks. After `n` ticks the model has run
//! `n × 112 / ticks a month` quarters, rounded down, so both end their months
//! together. The model is only brought up to date when something asks for it:
//! a train at a stop, a view or a digest. It comes to the same, and years without
//! a train are quicker in one go ([`Freight::advance_quarters`]).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use rt3_kit::catalogue::{self, Catalogue, Family};
use rt3_kit::companies::{speed_to_date, Counter, Finance};
use rt3_kit::events::kind::TrainClass;
use rt3_kit::profile::Rules;
use rt3_kit::typed::Locomotive;

use crate::effects::{Concerns, Standing};
use crate::freight::{
    self, Freight, Loaded, OpeningDraws, Output, Outside, Party, Placed, Taken, Unhashed,
    CELL_UNITS, KINDS, LEAST_LOADS, QUARTERS_A_MONTH,
};
use crate::territory::{Hauls, Territories, Way};
use crate::world::WorldError;

/// The version of these rules a new game is started with.
pub const FREIGHT_VERSION: u32 = SLOTS_VERSION;
/// Travellers take a service tower or a maintenance shed for a large station
/// ([`Freight::let_serve`]).
pub const POSTS_VERSION: u32 = 3;
/// Those who wait as a game begins are as many as in the original: the railways of a
/// map stand in the years before it, and those of a save wait on.
pub const TRAVELLERS_VERSION: u32 = 4;
/// A new building takes the place in the list of one that is gone, as in the original, and
/// travellers choose by that list. Before, it came last, behind the buildings of all the other
/// towns, and drew all who had passed those by.
pub const SLOTS_VERSION: u32 = 5;
/// How a new game has the upgrades that stand on its map, for the boot record of one whose
/// map has any.
pub const MAP_UPGRADES_VERSION: u32 = 1;
/// How a new game has the loads that its map gives once, for the boot record of one whose map
/// has any ([`Freight::make_once`]).
pub const FIRST_LOADS_VERSION: u32 = 1;
/// A station's price is held to where its cargo went until the very day that ends, however
/// often the freight is looked at.
pub const TO_THE_DAY_VERSION: u32 = 2;

/// Cars a train may have (`0x004ac6d0`; the manual says the same).
pub const MOST_CARS: usize = 8;
/// A car is only added for a cargo that gains more than this, in dollars
/// (`0x0047f910`).
const LEAST_GAIN: f32 = 1_500.0;
/// World units a train makes in a minute of the original's clock for each mile
/// an hour its speed gauge shows, measured between four saves of one trip.
const UNITS_PER_MPH_MINUTE: f64 = 0.003_83;
/// A quarter of a day of the original's clock.
const MINUTES_A_QUARTER: i64 = 360;
const MINUTES_A_MONTH: f64 = 40_320.0;
/// A car this full takes no more on.
const FULL: f32 = 0.9999;
/// What a load is worth in a game without a level ([`crate::level`]): as on *Easy*, for
/// every company.
pub(crate) const WITHOUT_A_LEVEL: f64 = 1.37;
/// What passengers pay more or less for a locomotive's looks, by its four grades
/// (`0x005f349c`).
const COMFORT: [f32; 4] = [0.9, 1.0, 1.1, 1.2];
/// What passengers pay on a train with a dining car, of what they would without.
const DINING: f64 = 1.2;
/// What they pay to board a famous train, of what they would another (`0x004679b6`).
const FAMOUS: f64 = 1.2;
/// What each car keeps of its worth as its train is sent to another stop (`0x0041b9e0`).
const SENT_ELSEWHERE: f32 = 0.91;
/// Where somebody goes who goes to no town: a farm or a mine.
pub const COUNTRY: &str = "the country";
/// The version of the rules of passengers, mail and troops a new game is started with
/// (`docs/evidence/express-v1.md`).
pub const EXPRESS_VERSION: u32 = 1;

/// What a train takes on at a stop (`0x0041e260`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum CargoChoice {
    /// Whatever gains most.
    #[default]
    AsItComes,
    /// Anything but passengers, mail and troops.
    Goods,
    /// Passengers, mail and troops.
    Express,
    /// These cargoes alone, by their names.
    Named(Vec<String>),
    /// Each car by itself, eight at the most (the original's *Custom Consist*, bit 6 of the
    /// byte at `+0x28` of a stop's order). None at all is a train that runs empty.
    Cars(Vec<CarChoice>),
}

/// What one car takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CarChoice {
    Any,
    Goods,
    Express,
    One(String),
}

impl CarChoice {
    /// The same for a train of nothing else.
    pub fn for_all(&self) -> CargoChoice {
        match self {
            CarChoice::Any => CargoChoice::AsItComes,
            CarChoice::Goods => CargoChoice::Goods,
            CarChoice::Express => CargoChoice::Express,
            CarChoice::One(name) => CargoChoice::Named(vec![name.clone()]),
        }
    }

    /// How closely it says what it takes: a car that has something stands in the place that
    /// says so most closely (`0x004ac857`).
    fn closeness(&self) -> u8 {
        match self {
            CarChoice::Any => 10,
            CarChoice::Goods | CarChoice::Express => 20,
            CarChoice::One(_) => 30,
        }
    }
}

impl CargoChoice {
    fn admits(&self, cargo: &freight::Cargo) -> bool {
        match self {
            CargoChoice::AsItComes => true,
            CargoChoice::Goods => !cargo.express,
            CargoChoice::Express => cargo.express,
            CargoChoice::Named(names) => names.contains(&cargo.name),
            CargoChoice::Cars(cars) => cars.iter().any(|car| car.for_all().admits(cargo)),
        }
    }

    /// The one cargo it names, if it names just one. By the rules of 1.06 that is taken
    /// whatever it gains (`0x0047fd45`). There a car names a cargo; here a train does, and
    /// one that names several stays with what is worth it (declared).
    pub fn only(&self) -> Option<&str> {
        match self {
            CargoChoice::Named(names) => match &names[..] {
                [one] => Some(one),
                _ => None,
            },
            _ => None,
        }
    }
}

/// A train's choice for all of its stops, and those of single stations.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CargoChoices {
    pub all: CargoChoice,
    pub at: BTreeMap<usize, CargoChoice>,
    /// How many cars of it.
    pub most: MostCars,
    /// The cars that carry nothing.
    pub extra: ExtraCars,
}

/// The two cars that carry nothing (`docs/evidence/caboose-v1.md`): each takes the place of
/// one that does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Extras {
    /// The train breaks down half as often.
    pub caboose: bool,
    /// Its passengers pay a fifth more.
    pub dining: bool,
}

impl Extras {
    pub fn count(self) -> usize {
        usize::from(self.caboose) + usize::from(self.dining)
    }

    /// Its text in the digest.
    pub(crate) fn text(self) -> &'static str {
        match (self.caboose, self.dining) {
            (false, false) => "none",
            (true, false) => "caboose",
            (false, true) => "diner",
            (true, true) => "both",
        }
    }
}

/// Which of them a train leaves its stops with, and single stations.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExtraCars {
    pub all: Extras,
    pub at: BTreeMap<usize, Extras>,
}

impl ExtraCars {
    pub fn at(&self, station: usize) -> Extras {
        self.at.get(&station).copied().unwrap_or(self.all)
    }
}

/// How many cars a train leaves its stops with at the most, and single stations. As many as
/// it was bought with where nothing is said.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MostCars {
    pub all: Option<usize>,
    pub at: BTreeMap<usize, usize>,
}

impl MostCars {
    /// How many it takes at a station, of a train that has `own` cars.
    pub fn at(&self, station: usize, own: usize) -> usize {
        let told = self.at.get(&station).copied().or(self.all);
        told.unwrap_or(own).min(MOST_CARS)
    }
}

impl CargoChoices {
    /// What it takes on at a station.
    pub fn at(&self, station: usize) -> &CargoChoice {
        self.at.get(&station).unwrap_or(&self.all)
    }

    /// With how many loaded cars it leaves a station at the most, of a train that has `own`:
    /// eight with those that carry nothing (`0x004bbed0`).
    pub fn cars_at(&self, station: usize, own: usize) -> usize {
        let room = MOST_CARS - self.extra.at(station).count();
        self.told_at(station, own).min(room)
    }

    /// How many it is told to take there: those that are chosen one by one, or a number.
    pub(crate) fn told_at(&self, station: usize, own: usize) -> usize {
        match self.at(station) {
            CargoChoice::Cars(cars) => cars.len(),
            _ => self.most.at(station, own),
        }
    }
}

/// A leg of a train's schedule as the freight's hands see it.
#[derive(Debug, Clone, Copy)]
pub struct Leg<'a> {
    pub from: usize,
    pub to: usize,
    pub cars: usize,
    pub locomotive: &'a str,
    pub choice: &'a CargoChoice,
    pub extras: Extras,
}

/// A freight model behind a lock, so that a view can bring it up to date.
#[derive(Debug)]
struct Live(Mutex<Freight>);

impl Clone for Live {
    fn clone(&self) -> Live {
        Live(Mutex::new(self.get().clone()))
    }
}

impl Live {
    fn get(&self) -> MutexGuard<'_, Freight> {
        // A panic under the lock leaves a model that is still whole enough to
        // read; nothing here catches one.
        self.0.lock().unwrap_or_else(|broken| broken.into_inner())
    }
}

/// What of a save's towns a game goes on from.
#[derive(Debug, Clone, Copy)]
pub struct SavedTowns {
    /// What they and their buildings made.
    pub loads: bool,
    /// How densely they are built up by now. Without it they start again from the map's.
    pub density: bool,
    /// The passengers, mail and troops that wait in it.
    pub waiting: bool,
    /// Their buildings' places in the list ([`SLOTS_VERSION`]).
    pub slots: bool,
    /// What their industries earned, and when they were put up. Without it each is as new.
    pub books: bool,
    /// Which industries are upgraded, and how far the others have come to it.
    pub upgrades: bool,
    /// Whether its cargo was made once, before the game ([`FIRST_LOADS_VERSION`]).
    pub first_loads: bool,
}

/// A map's freight at the opening of a game: a boot input of a session.
#[derive(Debug, Clone)]
pub struct Opening {
    /// The model at the end of its warm-up.
    pub freight: Freight,
    /// The town or region of each coarse cell.
    pub owners: Vec<u16>,
    /// The regions among them.
    pub regions: BTreeSet<u16>,
    /// Each locomotive's top speed in miles an hour, by its catalogue name.
    pub speeds: BTreeMap<String, f32>,
    /// How each looks to passengers, 0 to 3, likewise.
    pub looks: BTreeMap<String, u32>,
    /// The names of the towns.
    pub names: BTreeMap<u16, String>,
    /// What the kinds of its buildings cover.
    pub bodies: Option<freight::Bodies>,
}

/// How a map's freight is to open for a new game.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Wanted {
    /// Draws the towns as the original does.
    pub drawn: Option<OpeningDraws>,
    /// With passengers, mail and troops.
    pub express: bool,
    /// Records the loads of its towns in the year before, for rivals that go by them.
    pub town_loads: bool,
    /// On the map as the original corrects it ([`rt3_kit::corrections`]).
    pub corrected: bool,
    /// The railways on the map stand in the years before the game too, for who sets out then.
    pub early_rails: bool,
    /// New buildings take the places of those that are gone ([`SLOTS_VERSION`]).
    pub slots: bool,
    /// Industries that stand upgraded on the map are so ([`MAP_UPGRADES_VERSION`]).
    pub upgrades: bool,
    /// The map's cargo is made once, before the game ([`FIRST_LOADS_VERSION`]).
    pub first_loads: bool,
    /// Begins in another year than the map proposes.
    pub year: Option<u32>,
}

impl Opening {
    /// Reads a map's freight from the installation at `home` and runs the three
    /// years before a new game with the seed. A few seconds on a large map.
    pub fn read(map: &Path, home: &Path, seed: u64) -> Result<Opening, WorldError> {
        Opening::read_as(map, home, seed, false)
    }

    /// [`Opening::read`], with passengers, mail and troops if `express`.
    pub fn read_as(
        map: &Path,
        home: &Path,
        seed: u64,
        express: bool,
    ) -> Result<Opening, WorldError> {
        let wanted = Wanted {
            express,
            ..Wanted::default()
        };
        Self::read_wanted(map, home, seed, wanted)
    }

    /// [`Opening::read`] of a game that is wanted so.
    pub fn read_wanted(
        map: &Path,
        home: &Path,
        seed: u64,
        wanted: Wanted,
    ) -> Result<Opening, WorldError> {
        let loaded = freight::load_corrected(map, home, wanted.corrected)?;
        let engines = catalogue::locomotives(home)
            .map_err(|failure| WorldError::new(&home.join("Data/EngineTypes"), failure.detail()))?;
        Opening::of(map, loaded, &engines, seed, wanted)
    }

    /// [`Opening::read_as`] with the typed data of a catalogue that was read.
    pub fn read_with(
        rules: Rules,
        map: &Path,
        catalogue: &Catalogue,
        seed: u64,
        express: bool,
    ) -> Result<Opening, WorldError> {
        let wanted = Wanted {
            express,
            ..Wanted::default()
        };
        Self::read_wanted_with(rules, map, catalogue, seed, wanted)
    }

    /// [`Opening::read_wanted`] with a catalogue that was read.
    pub fn read_wanted_with(
        rules: Rules,
        map: &Path,
        catalogue: &Catalogue,
        seed: u64,
        wanted: Wanted,
    ) -> Result<Opening, WorldError> {
        let loaded = freight::load_corrected_with(rules, map, wanted.corrected, catalogue)?;
        Opening::of(map, loaded, &catalogue.locomotives, seed, wanted)
    }

    /// The locomotives come by their files, whose names without the `.lco`
    /// are the catalogue's.
    fn of(
        map: &Path,
        loaded: Loaded,
        engines: &Family<Locomotive>,
        seed: u64,
        wanted: Wanted,
    ) -> Result<Opening, WorldError> {
        let loaded = match wanted.year {
            Some(year) => loaded.begun_in(year),
            None => loaded,
        };
        let freight = loaded
            .open_for_builders(
                seed,
                wanted.drawn,
                wanted.express,
                wanted.town_loads,
                [
                    wanted.early_rails,
                    wanted.slots,
                    wanted.upgrades,
                    wanted.first_loads,
                ],
            )
            .map_err(|error| WorldError::new(map, error))?;
        Ok(Self::with_loaded(loaded, engines, freight, wanted.drawn))
    }

    /// Imports a save's placed buildings and freight state with this installation's types.
    /// It goes on from what its towns did as far as `from` says.
    pub fn from_saved_cells(
        path: &Path,
        bytes: &[u8],
        save: &rt3_kit::save::SaveGame,
        calendar: rt3_kit::calendar::Calendar,
        catalogue: &Catalogue,
        seed: u64,
        from: SavedTowns,
    ) -> Result<Opening, WorldError> {
        let loaded = freight::load_saved(path, bytes, catalogue)?;
        if loaded.map.buildings.len() != save.buildings.records.len() {
            return Err(WorldError::new(
                path,
                "some saved buildings have no known type",
            ));
        }
        let density = match from.density {
            false => None,
            true => Some(rt3_kit::trade::density_now(bytes).ok_or_else(|| {
                WorldError::new(path, "how dense the saved towns are does not read")
            })?),
        };
        let mut freight = loaded
            .open_saved(&save.tiles, calendar, seed, density)
            .map_err(|error| WorldError::new(path, error))?;
        if from.first_loads && rt3_kit::buildings::is_made_once(bytes) {
            freight.was_made_once(&loaded.rails.unload_only);
        }
        if from.waiting {
            let unread = || WorldError::new(path, "who waits in the save does not read");
            let groups = rt3_kit::express::read(bytes).ok_or_else(unread)?;
            let slots = save.buildings.records.iter().map(|one| one.slot);
            freight.wait_as_saved(&groups, &slots.collect::<Vec<_>>());
        }
        if from.slots {
            let slots = save.buildings.records.iter().map(|one| one.slot);
            freight.let_reuse_slots(Some(&slots.collect::<Vec<_>>()));
        }
        if from.books {
            let unread = || WorldError::new(path, "the books of the saved industries do not read");
            let books = save.buildings.records.iter();
            let books = books.map(|one| rt3_kit::buildings::books(&one.data));
            let books: Vec<_> = books.collect::<Option<_>>().ok_or_else(unread)?;
            freight.go_on_with_books(&books);
        }
        if from.upgrades {
            let saved = save.buildings.records.iter();
            let saved = saved.map(|one| rt3_kit::buildings::upgrade(&one.data));
            freight.go_on_with_upgrades(saved).ok_or_else(|| {
                WorldError::new(path, "the upgrades of the saved industries do not read")
            })?;
        }
        if from.loads {
            let unread = || WorldError::new(path, "what the saved towns make does not read");
            let towns = rt3_kit::cities::read(bytes).ok_or_else(unread)?.records;
            let towns = towns.iter().map(|town| {
                let id = u16::try_from(town.slot).ok()?;
                Some((id, town.loads_last_year()?))
            });
            let towns = towns.collect::<Option<_>>().ok_or_else(unread)?;
            let buildings = save.buildings.records.iter();
            let year = buildings.map(|one| rt3_kit::buildings::loads_this_year(&one.data));
            let year: Vec<f64> = year.collect::<Option<_>>().ok_or_else(unread)?;
            freight.go_on_with_town_loads(towns, &year);
        }
        let bodies = Some(loaded.saved_bodies());
        Ok(Opening {
            bodies,
            ..Self::with_loaded(loaded, &catalogue.locomotives, freight, None)
        })
    }

    fn with_loaded(
        loaded: Loaded,
        engines: &Family<Locomotive>,
        freight: Freight,
        drawn: Option<OpeningDraws>,
    ) -> Opening {
        let towns = &loaded.settlement.towns;
        let engines = || {
            let named = |(file, engine): &(String, Locomotive)| {
                (file[..file.len() - 4].to_owned(), engine.clone())
            };
            engines.iter().map(named)
        };
        let bodies = Some(loaded.bodies(drawn));
        Opening {
            bodies,
            regions: (towns.iter().filter(|town| town.region))
                .map(|town| town.id)
                .collect(),
            names: (towns.iter())
                .filter(|town| !town.region)
                .map(|town| (town.id, town.name.clone()))
                .collect(),
            freight,
            speeds: engines()
                .map(|(name, engine)| (name, engine.top_speed()))
                .collect(),
            looks: engines()
                .map(|(name, engine)| (name, engine.looks()))
                .collect(),
            owners: loaded.settlement.owners,
        }
    }
}

/// A car with what it carries.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Car {
    cargo: usize,
    /// At most 1.
    loads: f32,
    /// What it will be paid if nothing spoils, settled when it is loaded.
    value: f32,
    /// The part of the value that is left.
    kept: f32,
    /// What goods were worth where they were loaded. A view, not in the digest: it follows from
    /// the loading, and is asked for where the train is sent to another stop.
    cost: f32,
}

/// Loads of one cargo and the dollars that go with them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CargoLine {
    pub cargo: String,
    pub loads: f64,
    pub dollars: f64,
}

/// What the company's trains took from a station and brought to it: the loads, and the dollars
/// they were paid. What left counts when it is paid, at the end of its way.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Traffic {
    pub out: [f64; 2],
    pub into: [f64; 2],
}

impl Traffic {
    fn and(self, other: Traffic) -> Traffic {
        let add = |a: [f64; 2], b: [f64; 2]| [a[0] + b[0], a[1] + b[1]];
        Traffic {
            out: add(self.out, other.out),
            into: add(self.into, other.into),
        }
    }
}

/// A cargo at a station: what there is of it and what a load is worth.
#[derive(Debug, Clone, PartialEq)]
pub struct Goods {
    pub cargo: String,
    pub loads: f64,
    pub price: i32,
}

/// Passengers, mail or troops at a station that go to one town.
#[derive(Debug, Clone, PartialEq)]
pub struct Travellers {
    pub cargo: String,
    pub to: String,
    pub loads: f64,
    /// What a load would be paid for the whole way, on an ordinary locomotive.
    pub fare: f64,
    /// The stations that serve where they go.
    pub stations: Vec<usize>,
}

/// What a year's cargo came to.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Takings {
    pub year: i32,
    /// By cargo, the dearest first.
    pub lines: Vec<CargoLine>,
}

/// Loads hauled of a cargo, counted when they arrive.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Count {
    /// In this year, and in the years before.
    year: f32,
    before: f32,
}

/// What the original's trains count of a leg since they left (`0x004aead0`), in a game
/// that judges speeds.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Gait {
    /// World units run.
    run: f64,
    /// The mean speed in miles an hour. It is looked at as each week ends, so a leg
    /// between two such days has none: the original's, kept.
    mean: f32,
}

/// The miles loads were hauled and how fast, of one kind or of all, in a year
/// (`0x00423ef0`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Miles {
    loads: f32,
    /// The same, each times the train's mean speed.
    sped: f32,
}

/// How fast the company hauls: all, passengers, mail and troops, and goods.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Speeds {
    year: [Miles; 3],
    /// Of the finished years ([`speed_to_date`]).
    before: [f64; 3],
}

/// A trip's cars and what it was paid so far, by cargo.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Aboard {
    cars: Vec<Car>,
    /// Those that carry nothing: they are put on as it leaves a stop, and taken off at the
    /// next (`0x004acaf0`, `0x004adde0`).
    pub(crate) extras: Extras,
    /// The groups of passengers, mail and troops in them.
    parties: Vec<Party>,
    /// Where and when it left, and which of those it took there: what the stations
    /// learn a way from.
    left: Option<(usize, u64, [bool; 3])>,
    /// The station its cars were loaded at. A view, not in the digest.
    origin: Option<usize>,
    /// The days its goods have aged.
    day: u64,
    /// The territory it last stopped in, in a game that counts by territory.
    from: Option<i32>,
    /// The place of the town it last stopped in, in a game where towns' sizes change.
    town: Option<usize>,
    paid: BTreeMap<usize, (f64, f64)>,
    /// Its train is famous. It follows from the train, and is not in its words here.
    pub famous: bool,
    /// How the leg goes, in a game that judges speeds.
    gait: Option<Gait>,
}

impl Aboard {
    /// Whether the train has no car.
    pub fn is_empty(&self) -> bool {
        self.cars.is_empty()
    }

    /// How many cars it has, each with something in it.
    pub fn car_count(&self) -> usize {
        self.cars.len()
    }

    /// Its state in a line's words, for the session's digest.
    pub fn canonical(&self) -> String {
        let mut out = format!("day {}", self.day);
        if let Some(from) = self.from {
            write!(out, " from {from}").unwrap();
        }
        if let Some(town) = self.town {
            write!(out, " town {town}").unwrap();
        }
        for car in &self.cars {
            let [loads, value, kept] = [car.loads, car.value, car.kept].map(f32::to_bits);
            write!(out, " car {} {loads:x} {value:x} {kept:x}", car.cargo).unwrap();
        }
        for (cargo, (loads, dollars)) in &self.paid {
            let [loads, dollars] = [loads, dollars].map(|value| value.to_bits());
            write!(out, " paid {cargo} {loads:x} {dollars:x}").unwrap();
        }
        if self.extras != Extras::default() {
            write!(out, " extra {}", self.extras.text()).unwrap();
        }
        if let Some((from, tick, kinds)) = self.left {
            let kinds = kinds.map(u8::from);
            write!(out, " left {from} {tick} {kinds:?}").unwrap();
        }
        if let Some(gait) = &self.gait {
            let (run, mean) = (gait.run.to_bits(), gait.mean.to_bits());
            write!(out, " run {run:x} {mean:x}").unwrap();
        }
        for party in &self.parties {
            let (kind, to, value) = (party.kind, party.to, party.value.to_bits());
            let (patience, used) = (party.patience, party.used);
            write!(out, " party {kind} {to} {patience} {used} {value:x}").unwrap();
        }
        out
    }
}

/// The freight of a running game.
#[derive(Debug, Clone)]
pub struct Carriage {
    opening: Arc<Opening>,
    freight: Live,
    ticks_per_month: u32,
    aboard: Aboard,
    counts: Vec<Count>,
    /// The year of a town's first station, and the station.
    served: BTreeMap<u16, (i32, usize)>,
    /// The loads by territory, in a game that counts them.
    abroad: Option<Abroad>,
    /// What each year's cargo was paid, by cargo. A view, not in the digest.
    takings: BTreeMap<i32, BTreeMap<usize, (f64, f64)>>,
    /// The loads of each year times the miles they went: what travels, and goods. The same.
    miles: BTreeMap<i32, [f64; 2]>,
    /// What left each station and came to it, by the month, the game's first as the thirteenth:
    /// twelve were before it. A view, not in the digest.
    traffic: BTreeMap<usize, BTreeMap<u32, Traffic>>,
    /// The loads of each cargo that left a station and that came to it since the beginning, by the
    /// station and the cargo. A view, in no digest.
    hauls: BTreeMap<(usize, usize), [f64; 2]>,
    /// How fast the company hauls, in a game that judges it.
    speeds: Option<Speeds>,
    /// The version of the freight's own rules, from the start on.
    version: u32,
    /// Derived: the towers and sheds the freight knows of.
    posts: Vec<[f64; 2]>,
    /// The version of the rules by which the map's towns change, from the start on.
    towns: Option<u32>,
    /// The version of 1.06's own rules it is played by, from the start on.
    community: Option<u32>,
    /// What a load is multiplied by for the company whose place it is.
    pays: f64,
}

/// What is counted of one company's hauls.
#[derive(Debug, Clone, Default)]
pub(crate) struct Counts {
    loads: Vec<Count>,
    takings: BTreeMap<i32, BTreeMap<usize, (f64, f64)>>,
    miles: BTreeMap<i32, [f64; 2]>,
    traffic: BTreeMap<usize, BTreeMap<u32, Traffic>>,
    /// The loads of each cargo that left a station and that came to it since the beginning, by the
    /// station and the cargo. A view, in no digest.
    hauls: BTreeMap<(usize, usize), [f64; 2]>,
    abroad: Hauls,
    speeds: Option<Speeds>,
}

/// What is counted by territory.
#[derive(Debug, Clone)]
struct Abroad {
    map: Arc<Territories>,
    /// The territory each station stands in, by its own place.
    stations: BTreeMap<usize, i32>,
    hauls: Hauls,
}

impl Carriage {
    pub fn new(opening: Opening, ticks_per_month: u32) -> Carriage {
        let opening = Arc::new(opening);
        Carriage {
            freight: Live(Mutex::new(opening.freight.clone())),
            ticks_per_month,
            aboard: Aboard::default(),
            counts: vec![Count::default(); opening.freight.map().cargo.len()],
            served: BTreeMap::new(),
            takings: BTreeMap::new(),
            miles: BTreeMap::new(),
            traffic: BTreeMap::new(),
            hauls: BTreeMap::new(),
            abroad: None,
            speeds: None,
            version: 1,
            posts: Vec::new(),
            towns: None,
            community: None,
            pays: WITHOUT_A_LEVEL,
            opening,
        }
    }

    /// What every load is multiplied by from now on, for the company whose place it is.
    pub(crate) fn let_pay(&mut self, pays: f64) {
        self.pays = pays;
    }

    /// The same game before its first tick.
    pub fn restarted(&self) -> Carriage {
        let mut freight = self.opening.freight.clone();
        if let Some(version) = self.towns {
            freight.let_towns_change(version);
        }
        if self.community.is_some() {
            freight.play_community();
        }
        if self.version >= TO_THE_DAY_VERSION {
            freight.hold_to_the_day();
        }
        Carriage {
            freight: Live(Mutex::new(freight)),
            ticks_per_month: self.ticks_per_month,
            aboard: Aboard::default(),
            counts: vec![Count::default(); self.counts.len()],
            served: BTreeMap::new(),
            takings: BTreeMap::new(),
            miles: BTreeMap::new(),
            traffic: BTreeMap::new(),
            hauls: BTreeMap::new(),
            abroad: self.abroad.as_ref().map(|abroad| Abroad {
                map: Arc::clone(&abroad.map),
                stations: BTreeMap::new(),
                hauls: Hauls::default(),
            }),
            speeds: self.speeds.map(|_| Speeds::default()),
            version: self.version,
            posts: Vec::new(),
            towns: self.towns,
            pays: self.pays,
            community: self.community,
            opening: Arc::clone(&self.opening),
        }
    }

    /// Lets the map's towns change, before the first tick. Whether the freight has what
    /// they build by ([`Freight::let_towns_change`]).
    pub fn let_towns_change(&mut self, version: u32) -> bool {
        let changes = self.freight.get().let_towns_change(version);
        self.towns = changes.then_some(version);
        changes
    }

    /// Plays by a version of the freight's own rules, before the first tick.
    pub(crate) fn play_freight(&mut self, version: u32) {
        if version >= TO_THE_DAY_VERSION {
            self.freight.get().hold_to_the_day();
        }
        self.version = version;
    }

    /// The version of the rules by which the map's towns change; `None` where they do not.
    pub fn towns_version(&self) -> Option<u32> {
        self.towns
    }

    /// Plays by a version of 1.06's own rules, before the first tick.
    pub fn play_community(&mut self, version: u32) {
        self.freight.get().play_community();
        self.community = Some(version);
    }

    /// The version of 1.06's own rules it is played by; `None` for those of 1.05.
    pub fn community(&self) -> Option<u32> {
        self.community
    }

    /// Keeps how fast the company hauls from now on.
    pub fn count_speeds(&mut self) {
        self.speeds = Some(Speeds::default());
    }

    /// The counts of a company that has hauled nothing yet.
    pub(crate) fn no_counts(&self) -> Counts {
        Counts {
            loads: vec![Count::default(); self.counts.len()],
            speeds: self.speeds.map(|_| Speeds::default()),
            ..Counts::default()
        }
    }

    /// What a company's record has counted of its hauls and how fast they went.
    pub(crate) fn counts_of(&self, books: &Finance) -> Counts {
        // Slot 0 of the record is no cargo.
        let of = |cargo: usize| books.cargo.get(cargo + 1).copied().unwrap_or_default();
        Counts {
            loads: (0..self.counts.len())
                .map(|cargo| Count {
                    year: of(cargo).this_year,
                    before: of(cargo).prior_years,
                })
                .collect(),
            abroad: Hauls::of_the_record(&books.territories),
            speeds: Some(Speeds {
                year: books.haste.map(|one| Miles {
                    loads: one.miles,
                    sped: one.sped,
                }),
                before: books.haste.map(|one| one.before),
            }),
            ..Counts::default()
        }
    }

    /// Counts for another company from now on, and gives back what was counted for the
    /// last: the goods and the stations are the same for all.
    pub(crate) fn count_for(&mut self, other: &mut Counts) {
        std::mem::swap(&mut self.counts, &mut other.loads);
        std::mem::swap(&mut self.takings, &mut other.takings);
        std::mem::swap(&mut self.traffic, &mut other.traffic);
        std::mem::swap(&mut self.hauls, &mut other.hauls);
        std::mem::swap(&mut self.miles, &mut other.miles);
        std::mem::swap(&mut self.speeds, &mut other.speeds);
        if let Some(abroad) = &mut self.abroad {
            std::mem::swap(&mut abroad.hauls, &mut other.abroad);
        }
    }

    /// Loads another company has hauled, as [`Carriage::hauled`] and
    /// [`Carriage::hauled_by`] count them.
    pub(crate) fn hauled_of(
        &self,
        counts: &Counts,
        place: Option<(i32, Way)>,
        cargo: Option<&[u8]>,
        this_year: bool,
    ) -> Option<f64> {
        let cargo = match cargo {
            Some(name) => Some(self.carried(name)?),
            None => None,
        };
        if let Some((territory, way)) = place {
            self.abroad.as_ref()?;
            return Some(counts.abroad.loads(territory, way, cargo, this_year));
        }
        let of = |count: &Count| {
            let before = if this_year { 0.0 } else { count.before };
            f64::from(count.year + before)
        };
        Some(match cargo {
            Some(cargo) => of(&counts.loads[cargo]),
            None => counts.loads.iter().map(of).sum(),
        })
    }

    /// What a town pays more or less follows its first station, whoever has it
    /// (`0x00420350`): one that stood before those known now takes their place.
    pub(crate) fn stood_since(&mut self, id: usize, at: [f64; 2], year: i32) {
        let [x, z] = at.map(|at| at / CELL_UNITS);
        let town = self.opening.freight.map().ground.cell_at(x, z);
        let town = town.and_then(|cell| self.opening.owners.get(cell).copied());
        let known = town.and_then(|town| self.served.get_mut(&town));
        if let Some(first) = known.filter(|first| year < first.0) {
            *first = (year, id);
        }
    }

    /// A train has run so many units in a tick. As a week ends its speed, in units a
    /// tick, joins the mean of the leg (`0x004aead0`).
    pub fn move_on(&self, aboard: &mut Aboard, tick: u64, moved: f64, week_ends: Option<f64>) {
        const WEEK: f64 = MINUTES_A_MONTH / 4.0;
        let Some(gait) = &mut aboard.gait else {
            return;
        };
        gait.run += moved.max(0.0);
        let (Some(speed), Some((_, left, _))) = (week_ends, aboard.left) else {
            return;
        };
        let month = f64::from(self.ticks_per_month);
        let minutes = tick.saturating_sub(left) as f64 * MINUTES_A_MONTH / month;
        if minutes > 0.0 {
            let speed = speed * month / (UNITS_PER_MPH_MINUTE * MINUTES_A_MONTH);
            let week = minutes.min(WEEK);
            let mean = (f64::from(gait.mean) * (minutes - week) + speed * week) / minutes;
            gait.mean = mean as f32;
        }
    }

    /// The company's mean speed in miles an hour, of all it hauls or of one of the
    /// two kinds: of this year, or since the founding, which is that of the finished
    /// years alone (`0x0042a5d0`). `None` in a game that does not keep it.
    pub fn speed(&self, class: TrainClass, this_year: bool) -> Option<f64> {
        self.speeds.as_ref().map(|one| one.of(class, this_year))
    }

    /// Counts loads by the map's territories from now on.
    pub fn count_by(&mut self, map: Arc<Territories>) {
        self.abroad = Some(Abroad {
            map,
            stations: BTreeMap::new(),
            hauls: Hauls::default(),
        });
    }

    /// The territory a station stands in, where loads are counted by it.
    fn territory(&self, station: usize) -> Option<i32> {
        self.abroad.as_ref()?.stations.get(&station).copied()
    }

    /// How many units a tick a train runs up to: its locomotive's top speed.
    /// `None` for one the installation does not have.
    pub fn cruise(&self, locomotive: &str) -> Option<f64> {
        Some(self.a_tick(f64::from(*self.opening.speeds.get(locomotive)?)))
    }

    /// The units a train runs in a tick at so many miles an hour.
    pub(crate) fn a_tick(&self, speed: f64) -> f64 {
        speed * UNITS_PER_MPH_MINUTE * MINUTES_A_MONTH / f64::from(self.ticks_per_month)
    }

    /// The model as it stands after `tick` ticks.
    pub fn freight(&self, tick: u64) -> MutexGuard<'_, Freight> {
        let mut freight = self.freight.get();
        freight.advance_quarters(tick * QUARTERS_A_MONTH / u64::from(self.ticks_per_month));
        freight
    }

    /// Whether passengers left money at a house near a station that nobody took yet. It does
    /// not bring the freight up to date: that is done where something changes in it, and more
    /// often would be another game.
    pub(crate) fn was_visited(&self) -> bool {
        self.freight.get().was_visited()
    }

    /// Counts the industries' books as part of the game's state.
    pub fn keep_books(&mut self) {
        self.freight.get().keep_books();
    }

    /// Puts up a building of a kind and has it start at once. Its place among
    /// the buildings, or `None` for a kind or a place the model does not know.
    pub fn build_works(&self, tick: u64, kind: &str, at: [f64; 2]) -> Option<usize> {
        let mut freight = self.freight(tick);
        let [x, z] = at.map(|at| at / CELL_UNITS);
        let town = freight.map().ground.cell_at(x, z);
        let placed = Placed {
            kind: freight
                .map()
                .kinds
                .iter()
                .position(|one| one.name == kind)?,
            x,
            z,
            size: 1,
            town: town
                .and_then(|cell| self.opening.owners.get(cell).copied())
                .unwrap_or(0),
        };
        freight.build(&placed).ok()
    }

    /// Lets the events of a scenario change prices, output and the economy from
    /// `tick` on.
    pub fn set_outside(&self, tick: u64, economy: usize, standing: &Standing) {
        let mut freight = self.freight(tick);
        freight.set_economy(economy);
        let outside = self.outside(&freight, standing);
        freight.set_outside(outside);
    }

    fn outside(&self, freight: &Freight, standing: &Standing) -> Option<Outside> {
        let ours = |key: &str| {
            key.ends_with("-production")
                || key == "all-cargo-prices"
                || key.starts_with("price ")
                || key.starts_with("production ")
        };
        standing.sums().find(|(key, _, _)| ours(key))?;
        let cargo = &freight.map().cargo;
        let named = |what: &str, name: &str| format!("{what} {}", name.to_ascii_lowercase());
        // Prices know the game's effects alone (`0x00437d20`).
        let all = standing.factor("all-cargo-prices", Concerns::GAME);
        let price = |name: &str| all * standing.factor(&named("price", name), Concerns::GAME);
        let output = |concerns: Concerns| {
            let of = |key: &str| standing.factor(key, concerns);
            let every = of("all-cargo-production");
            Output {
                all: ["farm-mine-production", "factory-production"]
                    .map(|key| (every * of(key)) as f32),
                cargo: (cargo.iter())
                    .map(|one| of(&named("production", &one.name)) as f32)
                    .collect(),
            }
        };
        let made_in = |key: &str| ours(key) && key.contains("production");
        let lands = standing.territories(made_in);
        let map = self.abroad.as_ref().map(|abroad| &abroad.map);
        let mut outside = Outside {
            price: cargo.iter().map(|one| price(&one.name) as f32).collect(),
            made: BTreeMap::new(),
            lands: BTreeMap::new(),
        };
        for owned in [false, true] {
            for land in std::iter::once(0).chain(lands.iter().copied()) {
                let concerns = Concerns {
                    company: owned,
                    territory: Some(land).filter(|land| *land != 0),
                };
                outside.made.insert((owned, land), output(concerns));
            }
        }
        if let Some(map) = map.filter(|_| !lands.is_empty()) {
            for building in 0..freight.map().buildings.len() {
                let at = freight.place_of(building);
                let at = at.map(|(x, z)| [x * CELL_UNITS, z * CELL_UNITS]);
                let land = at.and_then(|at| map.counted_at(at));
                if let Some(land) = land.filter(|land| lands.contains(land)) {
                    outside.lands.insert(building, land);
                }
            }
        }
        Some(outside)
    }

    /// The type of building that has a name, in any letter case.
    pub fn kind_named(&self, name: &str) -> Option<String> {
        let mut kinds = self.opening.freight.map().kinds.iter();
        let kind = kinds.find(|kind| kind.name.eq_ignore_ascii_case(name))?;
        Some(kind.name.clone())
    }

    /// Whether trains carry a cargo, by its name: `None` for one the installation
    /// has not.
    pub fn carries(&self, cargo: &[u8]) -> Option<bool> {
        let kinds = &self.opening.freight.map().cargo;
        let kind = kinds
            .iter()
            .find(|kind| kind.name.as_bytes().eq_ignore_ascii_case(cargo))?;
        Some(!kind.express || self.has_express())
    }

    /// Whether passengers, mail and troops travel in this game.
    pub fn has_express(&self) -> bool {
        self.opening.freight.has_express()
    }

    /// A choice with the names of its cargoes as the map has them, or the first it
    /// does not trade.
    pub fn know_choice(&self, tick: u64, choice: &CargoChoice) -> Result<CargoChoice, String> {
        if let CargoChoice::Cars(cars) = choice {
            let known = |car: &CarChoice| -> Result<CarChoice, String> {
                Ok(match (car, self.know_choice(tick, &car.for_all())?) {
                    (CarChoice::One(_), CargoChoice::Named(mut names)) => {
                        CarChoice::One(names.remove(0))
                    }
                    (other, _) => other.clone(),
                })
            };
            let cars = cars.iter().map(known).collect::<Result<_, _>>()?;
            return Ok(CargoChoice::Cars(cars));
        }
        let CargoChoice::Named(names) = choice else {
            return Ok(choice.clone());
        };
        let freight = self.freight(tick);
        let known = |name: &String| {
            let cargo = freight.map().cargo.iter().enumerate();
            let mut found = cargo.filter(|(index, _)| freight.is_traded(*index));
            let found = found.find(|(_, cargo)| cargo.name.eq_ignore_ascii_case(name));
            found
                .map(|(_, cargo)| cargo.name.clone())
                .ok_or(name.clone())
        };
        let mut names = names.iter().map(known).collect::<Result<Vec<_>, _>>()?;
        names.sort();
        names.dedup();
        Ok(CargoChoice::Named(names))
    }

    /// Which of the three a choice lets aboard.
    fn lets(&self, choice: &CargoChoice) -> [bool; 3] {
        let cargo = &self.opening.freight.map().cargo;
        KINDS.map(|kind| {
            let mut found = cargo.iter();
            let found = found.find(|cargo| cargo.name.eq_ignore_ascii_case(kind));
            found.is_some_and(|cargo| choice.admits(cargo))
        })
    }

    /// Tells the stations of a train's stops, by what it takes on at each.
    pub fn announce(&self, tick: u64, stops: &[usize], choices: &CargoChoices) {
        if self.has_express() {
            let stops = stops
                .iter()
                .map(|&stop| (stop, self.lets(choices.at(stop))));
            let stops: Vec<_> = stops.collect();
            self.freight(tick).announce(&stops);
        }
    }

    /// Who waits at a station for where, the dearest way first.
    pub fn travellers(&self, tick: u64, year: i32, station: usize) -> Vec<Travellers> {
        let freight = self.freight(tick);
        let waiting = freight.waiting(station);
        let terms: Vec<f64> = waiting
            .iter()
            .map(|one| {
                let there = one
                    .goals
                    .first()
                    .map_or(1.0, |cell| self.premium_in(*cell, year));
                let here = freight.stop_cell(station);
                self.pays * here.map_or(1.0, |cell| self.premium_in(cell, year)) * there
            })
            .collect();
        let mut found: Vec<Travellers> = waiting
            .into_iter()
            .zip(terms)
            .map(|(one, terms)| {
                let mut stations: Vec<usize> = one
                    .goals
                    .iter()
                    .flat_map(|cell| freight.stations_for(*cell))
                    .collect();
                stations.sort_unstable();
                stations.dedup();
                let name = self.opening.names.get(&one.town).cloned();
                Travellers {
                    cargo: KINDS[one.kind].to_string(),
                    to: name.unwrap_or_else(|| COUNTRY.to_string()),
                    loads: f64::from(one.loads),
                    fare: f64::from(one.value / one.loads) * terms,
                    stations,
                }
            })
            .collect();
        // The regions between the towns are one to a reader.
        found.sort_by(|a, b| (&a.cargo, &a.to).cmp(&(&b.cargo, &b.to)));
        found.dedup_by(|next, one| {
            let same = one.cargo == next.cargo && one.to == next.to;
            if same {
                let loads = one.loads + next.loads;
                one.fare = (one.fare * one.loads + next.fare * next.loads) / loads;
                one.loads = loads;
                one.stations.append(&mut next.stations);
            }
            same
        });
        found.sort_by(|a, b| {
            let worth = |one: &Travellers| one.fare * one.loads;
            worth(b).total_cmp(&worth(a)).then(a.to.cmp(&b.to))
        });
        found
    }

    /// The loads of each year and the same times their miles: of what travels, and of goods.
    pub(crate) fn hauls_by_year(&self) -> impl Iterator<Item = (i32, [[f64; 2]; 2])> + '_ {
        let cargo = &self.opening.freight.map().cargo;
        self.takings.iter().map(move |(year, lines)| {
            let mut kinds = [[0.0; 2]; 2];
            for (index, (loads, _)) in lines {
                kinds[usize::from(!cargo[*index].express)][0] += loads;
            }
            let miles = self.miles.get(year).copied().unwrap_or_default();
            for (kind, miles) in kinds.iter_mut().zip(miles) {
                kind[1] = miles;
            }
            (*year, kinds)
        })
    }

    /// What each year's cargo was paid, the last year first.
    pub fn takings(&self) -> Vec<Takings> {
        let years = self.takings.iter().rev();
        years
            .map(|(year, lines)| {
                let mut lines = self.lines(lines.clone());
                lines.sort_by(|a, b| b.dollars.total_cmp(&a.dollars));
                Takings { year: *year, lines }
            })
            .collect()
    }

    /// What left a station and came to it in the last twelve months, this one among them.
    pub fn traffic(&self, tick: u64, station: usize) -> Traffic {
        let last = self.month_of(tick);
        let months = self.traffic.get(&station).into_iter().flatten();
        let lately = months.filter(|(month, _)| **month + 12 > last);
        lately.fold(Traffic::default(), |sum, (_, one)| sum.and(*one))
    }

    /// The loads of each cargo that left a station and that came to it with the company's trains
    /// since the game began. What left counts when it is paid, at the end of its way.
    pub fn hauls(&self, station: usize) -> Vec<(String, [f64; 2])> {
        let all = self.hauls.range((station, 0)..=(station, usize::MAX));
        let names = &self.opening.freight.map().cargo;
        all.map(|((_, cargo), loads)| (names[*cargo].name.clone(), *loads))
            .collect()
    }

    fn month_of(&self, tick: u64) -> u32 {
        (tick / u64::from(self.ticks_per_month.max(1))) as u32 + 12
    }

    /// What came to a station and left it before the game began, by the years: the one it
    /// begins in, of which so many months are over, and the last. Each is spread over its
    /// months (declared).
    pub(crate) fn moved_before(&mut self, station: usize, years: &[[f64; 4]; 2], over: u32) {
        let months = self.traffic.entry(station).or_default();
        let part = |[came, left, for_those, for_these]: [f64; 4], months: u32| {
            let part = |sum: f64| sum / f64::from(months.max(1));
            Traffic {
                out: [part(left), part(for_these)],
                into: [part(came), part(for_those)],
            }
        };
        let over = over.min(11);
        for ago in 1..=12 {
            let month = if ago <= over {
                part(years[0], over)
            } else {
                part(years[1], 12)
            };
            months.insert(12 - ago, month);
        }
        if over == 0 {
            months.insert(12, part(years[0], 1));
        }
    }

    /// Whether a cargo is of the three.
    pub fn is_express(&self, cargo: &str) -> bool {
        KINDS.iter().any(|kind| kind.eq_ignore_ascii_case(cargo))
    }

    /// The state of the economy the map opens in.
    pub fn first_economy(&self) -> usize {
        self.opening.freight.economy()
    }

    pub fn open_station(&mut self, tick: u64, (id, size): (usize, usize), at: [f64; 2], year: i32) {
        let mut freight = self.freight(tick);
        let [x, z] = at.map(|at| at / CELL_UNITS);
        // A station off the grid sells nothing; the order was checked.
        let opened = freight.open_stop_of(id, [x, z], size).is_ok();
        let town = freight.map().ground.cell_at(x, z);
        drop(freight);
        let town = town.and_then(|cell| self.opening.owners.get(cell).copied());
        if let (true, Some(town)) = (opened, town) {
            self.served.entry(town).or_insert((year, id));
        }
        if let Some(abroad) = &mut self.abroad {
            if let Some(territory) = abroad.map.counted_at(at) {
                abroad.stations.insert(id, territory);
            }
        }
    }

    /// Whether those who wait in a save wait on.
    pub(crate) fn takes_travellers_over(&self) -> bool {
        self.version >= TRAVELLERS_VERSION
    }

    /// Whether towers and sheds count for those who travel.
    pub(crate) fn counts_posts(&self) -> bool {
        self.version >= POSTS_VERSION
    }

    /// Tells the freight where the towers and sheds of all companies stand from this tick on.
    pub(crate) fn know_posts(&mut self, tick: u64, at: &[[f64; 2]]) {
        if self.posts != at {
            self.posts = at.to_vec();
            let cells: Vec<_> = at.iter().map(|at| at.map(|at| at / CELL_UNITS)).collect();
            self.freight(tick).let_serve(&cells);
        }
    }

    /// A station is larger now, and reaches as far as its size does.
    pub fn enlarge_station(&self, tick: u64, id: usize, size: usize) {
        self.freight(tick).enlarge_stop(id, size);
    }

    /// Takes back a station as if it had not been built.
    pub fn close_station(&mut self, tick: u64, id: usize) {
        self.freight(tick).close_stop(id);
        self.served.retain(|_, (_, first)| *first != id);
        if let Some(abroad) = &mut self.abroad {
            abroad.stations.remove(&id);
        }
    }

    /// Closes a station that is taken down. Its town is as old to the company as before.
    pub fn shut_station(&mut self, tick: u64, id: usize) {
        for (_, first) in self.served.values_mut().filter(|(_, first)| *first == id) {
            *first = usize::MAX;
        }
        self.close_station(tick, id);
    }

    /// What a station pays more or less for its town's age (`0x00420350`):
    /// new ones pay up to 15 % more, those of 20 years 10 % less, and in open
    /// country it is half as much.
    fn premium(&self, station: usize, year: i32) -> f64 {
        let cell = self.freight.get().stop_cell(station);
        cell.map_or(1.0, |cell| self.premium_in(cell, year))
    }

    /// The same of a coarse cell.
    fn premium_in(&self, cell: usize, year: i32) -> f64 {
        let Some(town) = self.opening.owners.get(cell) else {
            return 1.0;
        };
        let Some((since, _)) = self.served.get(town) else {
            return 1.0;
        };
        premium(year - since, self.opening.regions.contains(town))
    }

    /// Lets the goods aboard age to the present day (`0x0041bee0`), half as
    /// fast while the train stands at a station.
    fn age(&mut self, tick: u64, standing: bool) {
        let day = self.day(tick);
        let from = self.aboard.day;
        let mut cars = std::mem::take(&mut self.aboard.cars);
        for car in &mut cars {
            for passed in from..day {
                let keeps = self.keeps(car.cargo, passed, standing);
                car.kept = (keeps * f64::from(car.kept)) as f32;
            }
        }
        for party in &mut self.aboard.parties {
            party.ride(from, day);
        }
        (self.aboard.cars, self.aboard.day) = (cars, day);
    }

    /// How a cargo keeps in the day after so many of the model.
    fn keeps(&self, cargo: usize, day: u64, standing: bool) -> f64 {
        let map = self.opening.freight.map();
        let kind = &map.cargo[cargo];
        if !kind.express {
            return keeps(kind.factor, standing);
        }
        let year = map.start_year + (day / 336) as i32;
        let which = self.opening.freight.express_kind(cargo).unwrap_or(0);
        let keeps = freight::keeps(which, year);
        if standing {
            (keeps + 1.0) / 2.0
        } else {
            keeps
        }
    }

    /// The year a tick is in. A game from a save can have begun in the middle of one.
    fn year_of(&self, tick: u64) -> i32 {
        self.freight(tick).year()
    }

    /// Whole days of the model since the opening.
    fn day(&self, tick: u64) -> u64 {
        self.freight(tick).quarters() / 4
    }

    /// The train has come to a stop and will go on to the next: the station takes note
    /// of what it could fetch there, and the cars are loaded.
    pub fn load(&mut self, tick: u64, year: i32, leg: Leg) {
        let admits = self.admits(leg.choice);
        let cars = leg.cars.min(MOST_CARS);
        self.freight(tick).reckon(leg.from, leg.to, cars, admits);
        self.aboard.day = self.day(tick);
        self.aboard.from = self.territory(leg.from);
        self.aboard.origin = Some(leg.from);
        let town = self.freight(tick).town_of_stop(leg.from);
        self.aboard.town = town;
        self.depart(tick, leg);
        self.fill(tick, year, leg);
    }

    /// The train is about to leave: it takes on what has come meanwhile.
    pub fn top_up(&mut self, tick: u64, year: i32, leg: Leg) {
        self.age(tick, true);
        self.depart(tick, leg);
        self.fill(tick, year, leg);
    }

    fn depart(&mut self, tick: u64, leg: Leg) {
        self.aboard.gait = self.speeds.map(|_| Gait::default());
        if self.has_express() || self.speeds.is_some() {
            self.aboard.left = Some((leg.from, tick, self.lets(leg.choice)));
        }
    }

    /// The cargoes a choice admits, by their bits.
    fn admits(&self, choice: &CargoChoice) -> u64 {
        let cargo = self.opening.freight.map().cargo.iter().enumerate();
        cargo.fold(0, |set, (index, cargo)| {
            set | u64::from(choice.admits(cargo)) << index
        })
    }

    /// What a gain is multiplied by between two stations: the terms of the game, and of
    /// the towns.
    fn terms(&self, from: usize, to: usize, year: i32) -> f64 {
        self.pays * self.premium(from, year) * self.premium(to, year)
    }

    /// What a load of a cargo would cost the company from a station to another, as prices
    /// are now; `None` where it does not lose.
    pub fn would_lose(&self, (tick, year): (u64, i32), name: &str, way: [usize; 2]) -> Option<f64> {
        let cargo = self.carried(name.as_bytes())?;
        let [from, to] = way;
        let freight = self.freight(tick);
        let (here, there) = (
            freight.stop_price(from, cargo)?,
            freight.stop_price(to, cargo)?,
        );
        drop(freight);
        let express = self.opening.freight.map().cargo[cargo].express;
        let less = f64::from(here - there);
        (less > 0.0 && !express).then(|| less * self.terms(from, to, year))
    }

    /// Whether a train with such a choice takes on what it loses by.
    pub fn takes_at_a_loss(&self, choice: &CargoChoice) -> bool {
        self.community >= Some(4) && choice.only().is_some()
    }

    /// Fills the cars that have room, then adds cars while one is worth it
    /// (`0x004ac6d0`).
    fn fill(&mut self, tick: u64, year: i32, leg: Leg) {
        self.aboard.extras = leg.extras;
        let (from, to) = (leg.from, leg.to);
        if from == to {
            return;
        }
        let terms = self.terms(from, to, year);
        let fame = if self.aboard.famous { FAMOUS } else { 1.0 };
        let looks = self.opening.looks.get(leg.locomotive);
        let looks = looks.map_or(1.0, |looks| COMFORT[*looks.min(&3) as usize]);
        let wants = |choice: &CargoChoice| {
            let floor = if self.takes_at_a_loss(choice) {
                f32::NEG_INFINITY
            } else {
                LEAST_GAIN
            };
            (self.admits(choice), floor)
        };
        // The places of a train whose cars are chosen one by one.
        let places: Option<Vec<Place>> = match leg.choice {
            CargoChoice::Cars(cars) => Some(
                (cars.iter())
                    .map(|car| Place {
                        closeness: car.closeness(),
                        wants: wants(&car.for_all()),
                    })
                    .collect(),
            ),
            _ => None,
        };
        let whole = wants(leg.choice);
        let mut aboard = std::mem::take(&mut self.aboard.cars);
        let mut parties = std::mem::take(&mut self.aboard.parties);
        let mut freight = self.freight(tick);
        let mut fill = |freight: &mut Freight, car: &mut Car| {
            let Some(kind) = freight.express_kind(car.cargo) else {
                return fill_car(freight, car, from, to, terms);
            };
            if car.loads >= FULL {
                return;
            }
            let comfort = if kind == 0 { looks } else { 1.0 };
            let terms = if kind == 0 { terms * fame } else { terms };
            let (value, boarded) = freight.board((from, to), kind, 1.0 - car.loads, comfort);
            if boarded.is_empty() {
                return;
            }
            car.take_on(
                boarded.len() as f32 / 5.0,
                (terms * f64::from(value)) as f32,
            );
            parties.extend(boarded);
        };
        for car in &mut aboard {
            fill(&mut freight, car);
        }
        while aboard.len() < leg.cars.min(MOST_CARS) {
            let cargo = match &places {
                None => choose(&freight, (from, to), whole.0, whole.1),
                // Of those still empty the first that finds something.
                Some(places) => {
                    let free = free_places(places, &aboard).into_iter();
                    let mut found = free
                        .filter_map(|(admits, floor)| choose(&freight, (from, to), admits, floor));
                    found.next()
                }
            };
            let Some(cargo) = cargo else {
                break;
            };
            let mut car = Car {
                cargo,
                loads: 0.0,
                value: 0.0,
                kept: 1.0,
                cost: 0.0,
            };
            fill(&mut freight, &mut car);
            aboard.push(car);
        }
        drop(freight);
        (self.aboard.cars, self.aboard.parties) = (aboard, parties);
    }

    /// The train has come to a station: every car is paid and emptied into the
    /// station's cell, and its loads are counted (`0x004adf30`, `0x0041cbc0`). Those
    /// who are not there yet wait for another train. The dollars.
    pub fn unload(&mut self, tick: u64, at: usize) -> (f64, f64) {
        self.age(tick, false);
        let gait = self.aboard.gait.take();
        let origin = self.aboard.origin.take();
        let left = self.aboard.left.take().filter(|_| self.has_express());
        if let Some((from, left, kinds)) = left {
            let month = f64::from(self.ticks_per_month);
            let minutes = (tick - left) as f64 * MINUTES_A_MONTH / month;
            self.freight(tick)
                .learn_way(from, at, kinds, minutes as f32);
        }
        let cars = std::mem::take(&mut self.aboard.cars);
        let (from, to) = (self.aboard.from.take(), self.territory(at));
        let towns = [self.aboard.town.take(), self.freight(tick).town_of_stop(at)];
        let year = self.year_of(tick);
        let (mut total, mut fares) = (0.0, 0.0);
        let extras = std::mem::take(&mut self.aboard.extras);
        for car in cars.iter().filter(|car| car.loads > 0.0) {
            let paid = self.pays_now(car, extras);
            total += paid;
            if self.opening.freight.map().cargo[car.cargo].express {
                fares += paid;
            }
            let taken = self.takings.entry(year).or_default();
            for line in [
                self.aboard.paid.entry(car.cargo).or_default(),
                taken.entry(car.cargo).or_default(),
            ] {
                line.0 += f64::from(car.loads);
                line.1 += paid;
            }
            let (loads, month) = (f64::from(car.loads), self.month_of(tick));
            let sides = [
                (origin, [loads, paid], [0.0; 2]),
                (Some(at), [0.0; 2], [loads, paid]),
            ];
            for (station, out, into) in sides {
                let Some(station) = station else {
                    continue;
                };
                let months = self.traffic.entry(station).or_default();
                let sum = months.entry(month).or_default();
                *sum = sum.and(Traffic { out, into });
                let hauls = self.hauls.entry((station, car.cargo)).or_default();
                *hauls = [hauls[0] + out[0], hauls[1] + into[0]];
                months.retain(|one, _| one + 12 > month);
            }
            self.counts[car.cargo].year += car.loads;
            if let (Some(speeds), Some(gait)) = (&mut self.speeds, gait) {
                // A piece of track is half a mile.
                let miles = (gait.run / crate::bridge::PIECE).round() / 2.0;
                let miles = miles as f32 * car.loads;
                let express = self.opening.freight.map().cargo[car.cargo].express;
                self.miles.entry(year).or_default()[usize::from(!express)] += f64::from(miles);
                for kind in [0, if express { 1 } else { 2 }] {
                    speeds.year[kind].loads += miles;
                    speeds.year[kind].sped += miles * gait.mean;
                }
            }
            let (loads, [out_of, into]) = (f64::from(car.loads), towns);
            self.freight(tick).count_haul(out_of, into, loads, paid);
            if let Some(abroad) = &mut self.abroad {
                let paid = paid as f32;
                abroad.hauls.count(from, to, car.cargo, car.loads, paid);
            }
            if !self.opening.freight.map().cargo[car.cargo].express {
                self.freight(tick).bring(at, car.cargo, car.loads);
            }
        }
        let parties = std::mem::take(&mut self.aboard.parties);
        if !parties.is_empty() {
            self.freight(tick).alight(at, parties);
        }
        (total, fares)
    }

    /// The trip is over: what it was paid, by cargo.
    pub fn settle(&mut self) -> Vec<CargoLine> {
        let paid = std::mem::take(&mut self.aboard.paid);
        self.lines(paid)
    }

    /// Takes the train's goods away with a trip that ends on the way. Nobody
    /// has them; a trip that is taken up again gets them back.
    pub fn set_aside(&mut self) -> Aboard {
        std::mem::take(&mut self.aboard)
    }

    /// Gives one train's goods and what it was paid to the freight's hands and
    /// takes back what was there, in a game with several.
    pub fn exchange(&mut self, aboard: &mut Aboard) {
        std::mem::swap(&mut self.aboard, aboard);
    }

    /// Gives a station what it remembers of a cargo as a game is taken over. `sent` is the id
    /// of the station one was last taken to.
    pub(crate) fn remember(
        &self,
        tick: u64,
        id: usize,
        held: &crate::standing::Memory,
        sent: Option<usize>,
    ) {
        let Some(cargo) = self.carried(held.cargo.as_bytes()) else {
            return;
        };
        let quarters = |minutes: i64| minutes / MINUTES_A_QUARTER;
        let sent = sent.zip(held.sent.map(|(_, since)| quarters(since)));
        let asked = quarters(held.asked);
        self.freight(tick)
            .remember((id, cargo), (held.draw, held.fetch), asked, sent);
    }

    /// The goods of a train that is taken over as a game begins: what its cars hold, whether
    /// it stands at the stop `last` or has run so many pieces of track since. Their value was
    /// settled where they were loaded, so it is theirs. Who sits in them is not known: they
    /// pay as they arrive, and those who would go on by another train are gone.
    pub(crate) fn taken_over(
        &self,
        tick: u64,
        goods: &[crate::standing::Goods],
        (last, run): (usize, Option<f64>),
    ) -> Aboard {
        let cars = goods.iter().filter_map(|car| {
            Some(Car {
                cargo: self.carried(car.cargo.as_bytes())?,
                loads: car.loads,
                value: car.value,
                kept: car.kept,
                cost: car.cost,
            })
        });
        Aboard {
            cars: cars.take(MOST_CARS).collect(),
            day: self.day(tick),
            from: self.territory(last),
            origin: Some(last),
            town: self.freight(tick).town_of_stop(last),
            gait: run.and_then(|run| {
                let run = run * crate::bridge::PIECE;
                self.speeds.as_ref().map(|_| Gait {
                    run,
                    ..Gait::default()
                })
            }),
            ..Aboard::default()
        }
    }

    pub fn take_up(&mut self, tick: u64, aboard: Aboard) {
        self.aboard = aboard;
        self.aboard.day = self.day(tick);
    }

    fn lines(&self, sums: BTreeMap<usize, (f64, f64)>) -> Vec<CargoLine> {
        let cargo = &self.opening.freight.map().cargo;
        sums.into_iter()
            .map(|(index, (loads, dollars))| CargoLine {
                cargo: cargo[index].name.clone(),
                loads,
                dollars,
            })
            .collect()
    }

    /// What the train carries by cargo, and what it would be paid now.
    pub fn aboard(&self) -> Vec<CargoLine> {
        self.cargo_of(&self.aboard)
    }

    /// What the goods of a train are worth on the day of `tick`, as those of a
    /// running train age (`0x004a88e0`).
    pub fn worth(&self, aboard: &Aboard, tick: u64) -> f64 {
        let day = tick * QUARTERS_A_MONTH / u64::from(self.ticks_per_month) / 4;
        let car = |car: &Car| {
            let keeps = self.keeps(car.cargo, aboard.day, false);
            let worth = self.pays_now(car, aboard.extras);
            (aboard.day..day).fold(worth, |worth, _| worth * keeps)
        };
        aboard.cars.iter().map(car).sum()
    }

    /// The train is sent to another stop than the one it was loaded for (`0x004abca0`). Goods
    /// are priced anew for it, as the difference alone, without the terms of the game. They
    /// bring nothing where they came from, and passengers, mail and troops bring nothing
    /// anywhere, not even at the stop they boarded for.
    pub(crate) fn send_elsewhere(&self, tick: u64, aboard: &mut Aboard, to: usize) {
        let freight = self.freight(tick);
        let back = aboard.origin == Some(to);
        for car in aboard.cars.iter_mut().filter(|car| car.loads > 0.0) {
            let goods = !back && freight.express_kind(car.cargo).is_none();
            let price = goods.then(|| freight.stop_price(to, car.cargo)).flatten();
            car.value = price.map_or(0.0, |price| price as f32 * car.loads - car.cost);
            car.kept *= SENT_ELSEWHERE;
        }
    }

    /// What a car would bring now: passengers a fifth more with a dining car (`0x0041bf90`).
    fn pays_now(&self, car: &Car, extras: Extras) -> f64 {
        let pays = f64::from(car.value * car.kept);
        let name = &self.opening.freight.map().cargo[car.cargo].name;
        match extras.dining && name == KINDS[0] {
            true => pays * DINING,
            false => pays,
        }
    }

    /// How many cars of the train at hand have something in them.
    pub fn car_count(&self) -> usize {
        self.aboard.car_count()
    }

    /// The cargo of each car of a train.
    pub fn cars_of<'a>(&'a self, aboard: &'a Aboard) -> impl Iterator<Item = &'a str> {
        let cargo = &self.opening.freight.map().cargo;
        let cars = aboard.cars.iter();
        cars.map(|car| cargo[car.cargo].name.as_str())
    }

    /// The loads a train carries.
    pub fn loads_of(&self, aboard: &Aboard) -> f64 {
        aboard.cars.iter().map(|car| f64::from(car.loads)).sum()
    }

    /// Whether a train has a car of passengers, mail or troops.
    pub(crate) fn has_an_express_car(&self, aboard: &Aboard) -> bool {
        let cargo = &self.opening.freight.map().cargo;
        let mut cars = aboard.cars.iter().filter(|car| car.loads > 0.0);
        cars.any(|car| cargo[car.cargo].express)
    }

    /// The town nearest to a place, in a game that has them.
    pub(crate) fn nearest_town(&self, at: [f64; 2]) -> Option<String> {
        self.freight.get().nearest_town(at)
    }

    pub(crate) fn has_slow_date(&self) -> bool {
        self.freight.get().has_slow_date()
    }

    /// As [`Carriage::aboard`], of any train's goods.
    pub fn cargo_of(&self, aboard: &Aboard) -> Vec<CargoLine> {
        let mut sums: BTreeMap<usize, (f64, f64)> = BTreeMap::new();
        for car in &aboard.cars {
            let line = sums.entry(car.cargo).or_default();
            line.0 += f64::from(car.loads);
            line.1 += self.pays_now(car, aboard.extras);
        }
        self.lines(sums)
    }

    /// The same car by car, from the first behind the locomotive.
    pub fn each_car(&self, aboard: &Aboard) -> Vec<CargoLine> {
        let cargo = &self.opening.freight.map().cargo;
        let cars = aboard.cars.iter().map(|car| CargoLine {
            cargo: cargo[car.cargo].name.clone(),
            loads: f64::from(car.loads),
            dollars: self.pays_now(car, aboard.extras),
        });
        cars.collect()
    }

    /// What a station has and what each cargo is worth there.
    pub fn goods(&self, tick: u64, station: usize) -> Vec<Goods> {
        let freight = self.freight(tick);
        let offers = freight.offers(station);
        offers
            .into_iter()
            .map(|offer| Goods {
                cargo: freight.map().cargo[offer.cargo].name.clone(),
                loads: f64::from(offer.loads),
                price: offer.price,
            })
            .collect()
    }

    /// Loads hauled this year, or since the start: of one cargo by its name, or
    /// of all. `None` for one of the three in a game where they do not travel.
    pub fn hauled(&self, cargo: Option<&[u8]>, this_year: bool) -> Option<f64> {
        let count = |count: &Count| {
            let before = if this_year { 0.0 } else { count.before };
            f64::from(count.year + before)
        };
        let Some(name) = cargo else {
            return Some(self.counts.iter().map(count).sum());
        };
        Some(count(&self.counts[self.carried(name)?]))
    }

    /// Writes the loads a company has hauled to its books: all, those of the three that
    /// travel, and goods. The books only show them; the count by cargo is kept here, or in
    /// `other` for another company.
    pub(crate) fn count_into(&self, books: &mut Finance, other: Option<&Counts>) {
        let counts = other.map_or(&self.counts, |other| &other.loads);
        let mut sums = [Counter::default(); 3];
        for (count, cargo) in counts.iter().zip(&self.opening.freight.map().cargo) {
            for kind in [0, if cargo.express { 1 } else { 2 }] {
                sums[kind].this_year += count.year;
                sums[kind].prior_years += count.before;
            }
        }
        [books.loads, books.express_loads, books.freight_loads] = sums;
    }

    /// The number of a cargo that trains carry, by its name.
    fn carried(&self, name: &[u8]) -> Option<usize> {
        let kinds = &self.opening.freight.map().cargo;
        let index = kinds
            .iter()
            .position(|kind| kind.name.as_bytes().eq_ignore_ascii_case(name))?;
        (!kinds[index].express || self.has_express()).then_some(index)
    }

    /// As [`Carriage::hauled`], to or from a territory. `None` too in a game
    /// that does not count by territory.
    pub fn hauled_by(
        &self,
        territory: i32,
        way: Way,
        cargo: Option<&[u8]>,
        this_year: bool,
    ) -> Option<f64> {
        let abroad = self.abroad.as_ref()?;
        let cargo = match cargo {
            Some(name) => Some(self.carried(name)?),
            None => None,
        };
        Some(abroad.hauls.loads(territory, way, cargo, this_year))
    }

    /// What the loads to or from a territory were paid.
    pub fn revenue_by(&self, territory: i32, way: Way, this_year: bool) -> Option<f64> {
        let abroad = self.abroad.as_ref()?;
        Some(abroad.hauls.revenue(territory, way, this_year))
    }

    /// A year ends, so many after that of the founding: its loads join those of the
    /// years before.
    pub fn end_year(&mut self, years: i32) {
        if let Some(speeds) = &mut self.speeds {
            for (kind, miles) in std::mem::take(&mut speeds.year).iter().enumerate() {
                speeds.before[kind] = speed_to_date(speeds.before[kind], miles.speed(), years);
            }
        }
        for count in &mut self.counts {
            count.before += count.year;
            count.year = 0.0;
        }
        if let Some(abroad) = &mut self.abroad {
            abroad.hauls.end_year();
        }
    }

    /// What the game starts from, for the session's boot digest. The rest
    /// follows from the map, whose digest the boot record has, and the seed.
    pub fn boot_line(&self) -> String {
        let map = self.opening.freight.map();
        format!(
            "freight {} {} {} {}",
            self.version,
            map.ground.cells(),
            map.cargo.len(),
            map.buildings.len()
        )
    }

    /// The state in a line, for the session's digest: the model by its hash.
    /// The state's text up to the hash of [`Carriage::unhashed`].
    pub fn state_line(&self) -> String {
        let mut out = self.aboard.canonical();
        write_loads(&mut out, &self.counts);
        for (town, (year, id)) in &self.served {
            write!(out, " served {town} {year} {id}").unwrap();
        }
        if let Some(abroad) = &self.abroad {
            out.push_str(&abroad.hauls.canonical());
        }
        write_speeds(&mut out, self.speeds.as_ref());
        out.push_str(" model ");
        out
    }

    /// The model's state after `tick` ticks, whose hash ends the line.
    pub fn unhashed(&self, tick: u64) -> Unhashed {
        self.freight(tick).unhashed()
    }
}

fn write_loads(out: &mut String, counts: &[Count]) {
    for (cargo, count) in counts.iter().enumerate() {
        if *count != Count::default() {
            let [year, before] = [count.year, count.before].map(f32::to_bits);
            write!(out, " hauled {cargo} {year:x} {before:x}").unwrap();
        }
    }
}

fn write_speeds(out: &mut String, speeds: Option<&Speeds>) {
    let Some(speeds) = speeds else {
        return;
    };
    out.push_str(" speeds");
    for (miles, before) in speeds.year.iter().zip(speeds.before) {
        let [loads, sped] = [miles.loads, miles.sped].map(f32::to_bits);
        write!(out, " {loads:x} {sped:x} {:x}", before.to_bits()).unwrap();
    }
}

impl Counts {
    /// A company's mean speed, as [`Carriage::speed`] has it.
    pub(crate) fn speed(&self, class: TrainClass, this_year: bool) -> Option<f64> {
        self.speeds.as_ref().map(|one| one.of(class, this_year))
    }

    /// The counts in a line, for the session's digest.
    pub(crate) fn canonical(&self) -> String {
        let mut out = String::from("counts");
        write_loads(&mut out, &self.loads);
        out.push_str(&self.abroad.canonical());
        write_speeds(&mut out, self.speeds.as_ref());
        out.push('\n');
        out
    }
}

impl Speeds {
    fn of(&self, class: TrainClass, this_year: bool) -> f64 {
        let kind = match class {
            TrainClass::All => 0,
            TrainClass::Express => 1,
            TrainClass::Freight => 2,
        };
        if this_year {
            self.year[kind].speed()
        } else {
            self.before[kind]
        }
    }
}

impl Miles {
    /// Miles an hour (`0x0042a2e0`).
    fn speed(&self) -> f64 {
        f64::from(self.sped) / f64::from(self.loads).max(1.0)
    }
}

/// What a place pays more or less, `years` after its first station.
fn premium(years: i32, open_country: bool) -> f64 {
    // It is worked out as a year ends, so a year late.
    let age = (years - 1).clamp(0, 20);
    let mut factor = match age {
        0..3 => 1.0 + f64::from(3 - age) * 0.1,
        3..6 => 1.0,
        _ => 1.0 - f64::from(age - 6) * 0.01428,
    };
    if open_country {
        factor = (factor + 1.0) / 2.0;
    }
    (factor + 1.0) / 2.0
}

/// The cargo a car is added for: what gains most by going from one station to
/// the other, of those with half a load to take and a gain worth it
/// (`0x0047f910`): one of more than `floor`. Among equals the first by name.
fn choose(freight: &Freight, (from, to): (usize, usize), admits: u64, floor: f32) -> Option<usize> {
    let (mut best, mut most) = (None, floor);
    if freight.gives_nothing(from) {
        return None;
    }
    let mut weigh = |cargo: usize, loads: f32, gain: f32| {
        if loads >= LEAST_LOADS && (gain > most || gain == most && best > Some(cargo)) {
            (best, most) = (Some(cargo), gain);
        }
    };
    for offer in freight.offers(from) {
        if admits >> offer.cargo & 1 == 0 {
            continue;
        }
        let there = freight.stop_price(to, offer.cargo)?;
        let gain = match freight.boards_whatever_it_earns(offer.cargo) {
            Some(worth) => worth,
            None => (there - offer.price) as f32,
        };
        let gain = gain * offer.loads.min(1.0);
        weigh(offer.cargo, offer.loads, gain);
    }
    // For the three it is all they pay: they cost nothing where they wait.
    if freight.has_express() && !freight.is_made_once() {
        for cargo in 0..freight.map().cargo.len() {
            let kind = freight.express_kind(cargo);
            if let Some(kind) = kind.filter(|_| admits >> cargo & 1 != 0) {
                let (loads, value) = freight.would_board(from, to, kind);
                weigh(cargo, loads, value);
            }
        }
    }
    best
}

/// A place of a train whose cars are chosen one by one.
#[derive(Debug, Clone, Copy)]
struct Place {
    /// How closely it says what it takes ([`CarChoice::closeness`]).
    closeness: u8,
    /// The cargoes it takes, and what one of them has to gain.
    wants: (u64, f32),
}

/// What the places want that no car stands in, in their order (`0x004ac7e1`). Each car that
/// has something stands in the one that says most closely what it carries, the first of such.
fn free_places(places: &[Place], aboard: &[Car]) -> Vec<(u64, f32)> {
    let mut free: Vec<Option<Place>> = places.iter().copied().map(Some).collect();
    for car in aboard {
        let mut best: Option<(u8, usize)> = None;
        for (nth, place) in free.iter().enumerate() {
            let fits = place.filter(|place| place.wants.0 >> car.cargo & 1 != 0);
            if let Some(place) = fits.filter(|one| best.is_none_or(|best| one.closeness > best.0)) {
                best = Some((place.closeness, nth));
            }
        }
        if let Some((_, nth)) = best {
            free[nth] = None;
        }
    }
    free.into_iter()
        .flatten()
        .map(|place| place.wants)
        .collect()
}

/// Fills a car as far as the station has goods, and adds what they gain to its
/// value (`0x0041bb40`).
fn fill_car(freight: &mut Freight, car: &mut Car, from: usize, to: usize, terms: f64) {
    if car.loads >= FULL {
        return;
    }
    // What was lost before is forgotten (`0x0041bb40`, in both programs).
    car.value = car.value.max(0.0);
    let taken = freight.take(from, to, car.cargo, 1.0 - car.loads);
    if taken.loads <= 0.0 {
        return;
    }
    // A station that is gone gives nothing, and costs nothing by any rules.
    let price = freight.stop_price(to, car.cargo);
    let value = price.map_or(0.0, |price| {
        value(price as f32, taken, terms, freight.pays_losses())
    });
    car.take_on(taken.loads, value);
    car.cost += taken.worth;
}

impl Car {
    /// Adds fresh loads and what they will be paid.
    fn take_on(&mut self, taken: f32, value: f32) {
        let loads = (self.loads + taken).min(1.0);
        self.kept = (self.kept * self.loads + taken) / loads.max(0.001);
        self.loads = loads;
        self.value += value;
    }
}

/// What a car is paid for goods where a load is worth `price`: what they gain
/// over the place they come from, times the terms of the game and the towns. A loss
/// counts as nothing, and with `losses` as what it is (1.06, `0x0041bcd2`).
fn value(price: f32, goods: Taken, terms: f64, losses: bool) -> f32 {
    let gain = price * goods.loads - goods.worth;
    let gain = if losses { gain } else { gain.max(0.0) };
    (terms * f64::from(gain)) as f32
}

/// How a cargo keeps in a day, by its factor (`0x0041ede0`): half as much is
/// lost standing at a station.
fn keeps(factor: f32, standing: bool) -> f64 {
    let keeps = f64::from((1.0 - f64::from(factor) * 1.1 / 336.0) as f32);
    if standing {
        (keeps + 1.0) / 2.0
    } else {
        keeps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two cars of a game saved in the original a day after its first train
    /// loaded, on the normal level (1.13) between two new stations: what a load
    /// was worth at both ends, and the value and the part kept the cars held.
    #[test]
    fn a_car_is_worth_what_the_originals_save_says() {
        let terms = 1.13 * premium(0, false) * premium(0, false);
        for (here, there, held) in [
            (282_480.0, 298_640.0, 24_149.908),
            (302_064.0, 316_000.0, 20_826.307),
        ] {
            let goods = Taken {
                loads: 1.0,
                worth: here,
            };
            let value = value(there, goods, terms, false);
            assert!((value - held).abs() < 0.01, "{value} and {held}");
        }
        assert!((keeps(0.3, true) - 0.999_508_9).abs() < 1e-7);
        assert!((keeps(0.1, true) - 0.999_836_3).abs() < 1e-7);
    }

    /// The car that 1.06 filled with clothing at Gloucester for Bath, where a load is worth
    /// $4,064 less (`docs/evidence/named-car-v1.md`): what it held, and nothing by 1.05.
    #[test]
    fn a_car_that_loses_is_worth_what_the_patched_programs_save_says() {
        let terms = 1.13 * premium(0, false) * premium(0, false);
        let goods = || Taken {
            loads: 1.0,
            worth: 186_832.0,
        };
        let held = value(182_768.0, goods(), terms, true);
        assert!((held + 6_073.34).abs() < 0.01, "{held}");
        assert_eq!(value(182_768.0, goods(), terms, false), 0.0);
    }

    /// The boundary of rule B in `docs/evidence/rules-106-v1.md`: half a load worth
    /// $5,000 is topped up with half a load that costs $30,000 a load, where the price
    /// there is $2,000 less, the same, and $2,000 more.
    #[test]
    fn by_the_rules_of_1_06_a_loss_is_taken_from_the_cars_value() {
        let topped = |there: f32, losses: bool| {
            let mut car = Car {
                cargo: 0,
                loads: 0.5,
                value: 5_000.0,
                kept: 1.0,
                cost: 0.0,
            };
            let goods = Taken {
                loads: 0.5,
                worth: 15_000.0,
            };
            car.take_on(goods.loads, value(there, goods, 1.0, losses));
            car.value
        };
        assert_eq!(
            [28_000.0, 30_000.0, 32_000.0].map(|there| topped(there, false)),
            [5_000.0, 5_000.0, 6_000.0]
        );
        assert_eq!(
            [28_000.0, 30_000.0, 32_000.0].map(|there| topped(there, true)),
            [4_000.0, 5_000.0, 6_000.0]
        );
    }

    /// The manual: up to 15 % more at first, nothing from the fourth year, 10 %
    /// less after twenty, and about half of that in open country.
    #[test]
    fn a_places_terms_follow_its_age_as_the_manual_says() {
        let near = |years, open, terms: f64| (premium(years, open) - terms).abs() < 1e-3;
        assert!(near(0, false, 1.15) && near(1, false, 1.15));
        assert!(near(2, false, 1.10) && near(3, false, 1.05));
        assert!(near(4, false, 1.0) && near(6, false, 1.0));
        assert!(near(21, false, 0.9) && near(60, false, 0.9));
        assert!(near(0, true, 1.075) && near(60, true, 0.95));
    }
}
