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

use rt3_kit::typed::{scan_family, Locomotive};

use crate::effects::{Concerns, Standing};
use crate::freight::{
    self, Freight, Output, Outside, Placed, Taken, Unhashed, CELL_UNITS, LEAST_LOADS,
    QUARTERS_A_MONTH,
};
use crate::territory::{Hauls, Territories, Way};
use crate::world::WorldError;

/// The version of these rules a new game is started with.
pub const FREIGHT_VERSION: u32 = 1;

/// Cars a train may have (`0x004ac6d0`; the manual says the same).
pub const MOST_CARS: usize = 8;
/// A car is only added for a cargo that gains more than this, in dollars
/// (`0x0047f910`).
const LEAST_GAIN: f32 = 1_500.0;
/// World units a train makes in a minute of the original's clock for each mile
/// an hour its speed gauge shows, measured between four saves of one trip.
const UNITS_PER_MPH_MINUTE: f64 = 0.003_83;
const MINUTES_A_MONTH: f64 = 40_320.0;
/// A car this full takes no more on.
const FULL: f32 = 0.9999;
/// Declared: a game pays as the original does on Easy, where its start cash
/// comes from too. The original's four levels pay 1.37, 1.13, 1.03 and 0.93
/// (`0x005f3c98`).
const DIFFICULTY: f64 = 1.37;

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
}

impl Opening {
    /// Reads a map's freight from the installation at `home` and runs the three
    /// years before a new game with the seed. A few seconds on a large map.
    pub fn read(map: &Path, home: &Path, seed: u64) -> Result<Opening, WorldError> {
        let loaded = freight::load(map, home)?;
        let freight = loaded.open(seed);
        let regions = loaded.settlement.towns.iter().filter(|town| town.region);
        Ok(Opening {
            regions: regions.map(|town| town.id).collect(),
            freight: freight.map_err(|error| WorldError::new(map, error))?,
            owners: loaded.settlement.owners,
            speeds: locomotives(home)?
                .into_iter()
                .map(|(file, engine)| (file[..file.len() - 4].to_owned(), engine.floats[0]))
                .collect(),
        })
    }
}

/// The installation's locomotives by their files, whose names without the
/// `.lco` are the catalogue's.
fn locomotives(home: &Path) -> Result<Vec<(String, Locomotive)>, WorldError> {
    let dir = home.join("Data/EngineTypes");
    let scan = scan_family(&dir, "lco", Locomotive::parse);
    match scan.failures.into_iter().next() {
        Some(failure) => Err(WorldError::new(&dir, failure.detail().to_owned())),
        None => Ok(scan.records),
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
}

/// Loads of one cargo and the dollars that go with them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CargoLine {
    pub cargo: String,
    pub loads: f64,
    pub dollars: f64,
}

/// A cargo at a station: what there is of it and what a load is worth.
#[derive(Debug, Clone, PartialEq)]
pub struct Goods {
    pub cargo: String,
    pub loads: f64,
    pub price: i32,
}

/// Loads hauled of a cargo, counted when they arrive.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Count {
    /// In this year, and in the years before.
    year: f32,
    before: f32,
}

/// A trip's cars and what it was paid so far, by cargo.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Aboard {
    cars: Vec<Car>,
    /// The days its goods have aged.
    day: u64,
    /// The territory it last stopped in, in a game that counts by territory.
    from: Option<i32>,
    paid: BTreeMap<usize, (f64, f64)>,
}

impl Aboard {
    /// Its state in a line's words, for the session's digest.
    pub fn canonical(&self) -> String {
        let mut out = format!("day {}", self.day);
        if let Some(from) = self.from {
            write!(out, " from {from}").unwrap();
        }
        for car in &self.cars {
            let [loads, value, kept] = [car.loads, car.value, car.kept].map(f32::to_bits);
            write!(out, " car {} {loads:x} {value:x} {kept:x}", car.cargo).unwrap();
        }
        for (cargo, (loads, dollars)) in &self.paid {
            let [loads, dollars] = [loads, dollars].map(|value| value.to_bits());
            write!(out, " paid {cargo} {loads:x} {dollars:x}").unwrap();
        }
        out
    }
}

/// The freight of a running game.
#[derive(Debug, Clone)]
pub(crate) struct Carriage {
    opening: Arc<Opening>,
    freight: Live,
    ticks_per_month: u32,
    aboard: Aboard,
    counts: Vec<Count>,
    /// The year of a town's first station, and the station.
    served: BTreeMap<u16, (i32, usize)>,
    /// The loads by territory, in a game that counts them.
    abroad: Option<Abroad>,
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
            abroad: None,
            opening,
        }
    }

    /// The same game before its first tick.
    pub fn restarted(&self) -> Carriage {
        Carriage {
            freight: Live(Mutex::new(self.opening.freight.clone())),
            ticks_per_month: self.ticks_per_month,
            aboard: Aboard::default(),
            counts: vec![Count::default(); self.counts.len()],
            served: BTreeMap::new(),
            abroad: self.abroad.as_ref().map(|abroad| Abroad {
                map: Arc::clone(&abroad.map),
                stations: BTreeMap::new(),
                hauls: Hauls::default(),
            }),
            opening: Arc::clone(&self.opening),
        }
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
        let speed = f64::from(*self.opening.speeds.get(locomotive)?);
        Some(speed * UNITS_PER_MPH_MINUTE * MINUTES_A_MONTH / f64::from(self.ticks_per_month))
    }

    /// The model as it stands after `tick` ticks.
    pub fn freight(&self, tick: u64) -> MutexGuard<'_, Freight> {
        let mut freight = self.freight.get();
        freight.advance_quarters(tick * QUARTERS_A_MONTH / u64::from(self.ticks_per_month));
        freight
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
        Some(!kind.express)
    }

    /// The state of the economy the map opens in.
    pub fn first_economy(&self) -> usize {
        self.opening.freight.economy()
    }

    pub fn open_station(&mut self, tick: u64, id: usize, at: [f64; 2], year: i32) {
        let mut freight = self.freight(tick);
        let [x, z] = at.map(|at| at / CELL_UNITS);
        // A station off the grid sells nothing; the order was checked.
        let opened = freight.open_stop(id, x, z).is_ok();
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

    /// Takes back a station as if it had not been built.
    pub fn close_station(&mut self, tick: u64, id: usize) {
        self.freight(tick).close_stop(id);
        self.served.retain(|_, (_, first)| *first != id);
        if let Some(abroad) = &mut self.abroad {
            abroad.stations.remove(&id);
        }
    }

    /// What a station pays more or less for its town's age (`0x00420350`):
    /// new ones pay up to 15 % more, those of 20 years 10 % less, and in open
    /// country it is half as much.
    fn premium(&self, station: usize, year: i32) -> f64 {
        let freight = self.freight.get();
        let cell = freight.stop_cell(station);
        let Some(town) = cell.and_then(|cell| self.opening.owners.get(cell)) else {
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
        let kinds = &self.opening.freight.map().cargo;
        for car in &mut self.aboard.cars {
            let keeps = keeps(kinds[car.cargo].factor, standing);
            for _ in self.aboard.day..day {
                car.kept = (keeps * f64::from(car.kept)) as f32;
            }
        }
        self.aboard.day = day;
    }

    /// Whole days of the model since the opening.
    fn day(&self, tick: u64) -> u64 {
        self.freight(tick).quarters() / 4
    }

    /// The train has come to `from` and will go to `to`: the station takes note
    /// of what it could fetch there, and up to `cars` cars are loaded.
    pub fn load(&mut self, tick: u64, year: i32, from: usize, to: usize, cars: usize) {
        self.freight(tick).reckon(from, to, cars.min(MOST_CARS));
        self.aboard.day = self.day(tick);
        self.aboard.from = self.territory(from);
        self.fill(tick, year, from, to, cars);
    }

    /// The train is about to leave: it takes on what has come meanwhile.
    pub fn top_up(&mut self, tick: u64, year: i32, from: usize, to: usize, cars: usize) {
        self.age(tick, true);
        self.fill(tick, year, from, to, cars);
    }

    /// Fills the cars that have room, then adds cars while one is worth it
    /// (`0x004ac6d0`).
    fn fill(&mut self, tick: u64, year: i32, from: usize, to: usize, cars: usize) {
        if from == to {
            return;
        }
        let terms = DIFFICULTY * self.premium(from, year) * self.premium(to, year);
        let mut aboard = std::mem::take(&mut self.aboard.cars);
        let mut freight = self.freight(tick);
        for car in &mut aboard {
            fill_car(&mut freight, car, from, to, terms);
        }
        while aboard.len() < cars.min(MOST_CARS) {
            let Some(cargo) = choose(&freight, from, to) else {
                break;
            };
            let mut car = Car {
                cargo,
                loads: 0.0,
                value: 0.0,
                kept: 1.0,
            };
            fill_car(&mut freight, &mut car, from, to, terms);
            aboard.push(car);
        }
        drop(freight);
        self.aboard.cars = aboard;
    }

    /// The train has come to a station: every car is paid and emptied into the
    /// station's cell, and its loads are counted (`0x004adf30`, `0x0041cbc0`).
    /// The dollars.
    pub fn unload(&mut self, tick: u64, at: usize) -> f64 {
        self.age(tick, false);
        let cars = std::mem::take(&mut self.aboard.cars);
        let (from, to) = (self.aboard.from.take(), self.territory(at));
        let mut total = 0.0;
        for car in cars.iter().filter(|car| car.loads > 0.0) {
            let paid = f64::from(car.value * car.kept);
            total += paid;
            let line = self.aboard.paid.entry(car.cargo).or_default();
            line.0 += f64::from(car.loads);
            line.1 += paid;
            self.counts[car.cargo].year += car.loads;
            if let Some(abroad) = &mut self.abroad {
                let paid = paid as f32;
                abroad.hauls.count(from, to, car.cargo, car.loads, paid);
            }
            self.freight(tick).bring(at, car.cargo, car.loads);
        }
        total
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
        let kinds = &self.opening.freight.map().cargo;
        let car = |car: &Car| {
            let keeps = keeps(kinds[car.cargo].factor, false);
            (aboard.day..day).fold(f64::from(car.value * car.kept), |worth, _| worth * keeps)
        };
        aboard.cars.iter().map(car).sum()
    }

    /// As [`Carriage::aboard`], of any train's goods.
    pub fn cargo_of(&self, aboard: &Aboard) -> Vec<CargoLine> {
        let mut sums: BTreeMap<usize, (f64, f64)> = BTreeMap::new();
        for car in &aboard.cars {
            let line = sums.entry(car.cargo).or_default();
            line.0 += f64::from(car.loads);
            line.1 += f64::from(car.value * car.kept);
        }
        self.lines(sums)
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
    /// of all. `None` for a cargo that is not freight, which is not carried yet.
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

    /// The number of a cargo that trains carry, by its name.
    fn carried(&self, name: &[u8]) -> Option<usize> {
        let kinds = &self.opening.freight.map().cargo;
        let index = kinds
            .iter()
            .position(|kind| kind.name.as_bytes().eq_ignore_ascii_case(name))?;
        (!kinds[index].express).then_some(index)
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

    /// A year ends: its loads join those of the years before.
    pub fn end_year(&mut self) {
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
            "freight {FREIGHT_VERSION} {} {} {}",
            map.ground.cells(),
            map.cargo.len(),
            map.buildings.len()
        )
    }

    /// The state in a line, for the session's digest: the model by its hash.
    /// The state's text up to the hash of [`Carriage::unhashed`].
    pub fn state_line(&self) -> String {
        let mut out = self.aboard.canonical();
        for (cargo, count) in self.counts.iter().enumerate() {
            if *count != Count::default() {
                let [year, before] = [count.year, count.before].map(f32::to_bits);
                write!(out, " hauled {cargo} {year:x} {before:x}").unwrap();
            }
        }
        for (town, (year, id)) in &self.served {
            write!(out, " served {town} {year} {id}").unwrap();
        }
        if let Some(abroad) = &self.abroad {
            out.push_str(&abroad.hauls.canonical());
        }
        out.push_str(" model ");
        out
    }

    /// The model's state after `tick` ticks, whose hash ends the line.
    pub fn unhashed(&self, tick: u64) -> Unhashed {
        self.freight(tick).unhashed()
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
/// (`0x0047f910`). Among equals the first by name.
fn choose(freight: &Freight, from: usize, to: usize) -> Option<usize> {
    let (mut best, mut most) = (None, LEAST_GAIN);
    for offer in freight.offers(from) {
        let there = freight.stop_price(to, offer.cargo)?;
        let gain = (there - offer.price) as f32 * offer.loads.min(1.0);
        if offer.loads >= LEAST_LOADS && gain > most {
            (best, most) = (Some(offer.cargo), gain);
        }
    }
    best
}

/// Fills a car as far as the station has goods, and adds what they gain to its
/// value (`0x0041bb40`).
fn fill_car(freight: &mut Freight, car: &mut Car, from: usize, to: usize, terms: f64) {
    if car.loads >= FULL {
        return;
    }
    let taken = freight.take(from, to, car.cargo, 1.0 - car.loads);
    if taken.loads <= 0.0 {
        return;
    }
    let price = freight.stop_price(to, car.cargo).unwrap_or(0) as f32;
    let value = value(price, taken, terms);
    let loads = (car.loads + taken.loads).min(1.0);
    car.kept = (car.kept * car.loads + taken.loads) / loads.max(0.001);
    car.loads = loads;
    car.value += value;
}

/// What a car is paid for goods where a load is worth `price`: what they gain
/// over the place they come from, times the terms of the game and the towns.
fn value(price: f32, goods: Taken, terms: f64) -> f32 {
    let gain = (price * goods.loads - goods.worth).max(0.0);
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
            let value = value(there, goods, terms);
            assert!((value - held).abs() < 0.01, "{value} and {held}");
        }
        assert!((keeps(0.3, true) - 0.999_508_9).abs() < 1e-7);
        assert!((keeps(0.1, true) - 0.999_836_3).abs() < 1e-7);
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
