//! What the bot reckons where a person sees nothing (#556). The original tells nothing of the
//! people who want to travel until two places are joined, and nothing of the time or the fuel a
//! train would take over a line. So the bot has guesses, stated beforehand, and corrects them
//! at each year's end by what its own stations and trains show
//! (`docs/evidence/bot-blinkers-v1.md`).

use engine::carriage::Travellers;
use engine::pull::UNITS_PER_MPH_MINUTE;
use rt3_kit::companies::Line;

use super::{distance, Heading, Player, MINUTES_A_YEAR};
use std::collections::BTreeMap;

use serde_json::{json, Value};

/// The version of the bot that `objective` plays, for the record of its games: 1 read all the
/// session has, and is played as `objective-1` for comparison. 2 knows what a person does, and
/// 3 has the goal's true date too, and puts money by for it only as that comes near. 4 builds
/// as the original asks where the map binds track together (`joined.rs`). 5 chooses among
/// several places for a station where houses stand in the way (`places.rs`). 6 lays the lines for which
/// the map offers something (`offers.rs`). 7 took what a city pays for being connected off the
/// cost of the line, and was left out. 8 is 6 with a wire over its railway where electric
/// locomotives are worth it (`wire.rs`). 9 looks round sooner while it has no train, and waits
/// for its trial as a patch (`docs/evidence/bot-look-v1.md`). 10 is 8 that takes the new
/// stations back with a line it does not keep (`docs/evidence/bot-stations-v1.md`).
/// 11 is 10 whose new lines leave its own track where that is worth it (`branch.rs`,
/// `docs/evidence/bot-branch-v1.md`). 12 is 11 that puts stations at industry by its own track
/// (`stops.rs`, `docs/evidence/bot-stops-v1.md`), and held its trial narrowly. 13 is 12 that
/// reckons with what industry makes (`makers.rs`, `docs/evidence/bot-yield-v1.md`), and missed its
/// trial. 14 is 13 that reckons that a load gains half as much from the second year on, held its
/// trial, and is in use. 15 is 14 that looks for the ways to all places of a town at once and does
/// not give up before the map ends (`places.rs`, #783), and is on trial.
pub(crate) const BOT_VERSION: u32 = 14;

/// The others that can be played, as `objective-10` and so on: for comparison, and for a trial.
pub(crate) const BOT_OTHERS: [u32; 6] = [8, 10, 11, 12, 13, 15];

/// Loads that wait at one place for another, for a thousand pairs of houses, by the way
/// between them: the mean of the first day of 32 maps with seeds 1 and 2.
const BY_WAY: [(f64, f64); 5] = [
    (3_000.0, 8.6),
    (6_000.0, 4.8),
    (9_000.0, 1.6),
    (12_000.0, 0.85),
    (15_000.0, 0.48),
];
const FARTHER: f64 = 0.1;

/// What the bot has made of what it was shown so far.
#[derive(Debug, Clone)]
pub(super) struct Sight {
    /// The houses a station at each town would reach, as its preview counts them.
    pub(super) houses: Vec<f64>,
    /// What its own stations tell of travellers, over what the table says for them.
    more_than_table: f64,
    /// The mean fare for a unit of way.
    fare_a_unit: f64,
    /// What its trains made of the speeds in the tables of their locomotives, last year.
    part_of_speed: f64,
    /// What a train took of fuel last year; none before there was one.
    fuel_a_year: Option<f64>,
}

impl Sight {
    pub(super) fn new(towns: usize) -> Sight {
        Sight {
            houses: vec![0.0; towns],
            more_than_table: 1.0,
            fare_a_unit: 6.6,
            part_of_speed: 0.5,
            fuel_a_year: None,
        }
    }

    /// What it has made of it, for [`super::kept`].
    pub(super) fn keep(&self, exact: fn(f64) -> Value) -> Value {
        json!({
            "houses": self.houses.iter().map(|one| exact(*one)).collect::<Vec<_>>(),
            "more_than_table": exact(self.more_than_table),
            "fare_a_unit": exact(self.fare_a_unit),
            "part_of_speed": exact(self.part_of_speed),
            "fuel_a_year": self.fuel_a_year.map(exact),
        })
    }

    pub(super) fn again(kept: &Value, number: fn(&Value) -> Option<f64>) -> Option<Sight> {
        let fuel = &kept["fuel_a_year"];
        Some(Sight {
            houses: kept["houses"]
                .as_array()?
                .iter()
                .map(number)
                .collect::<Option<_>>()?,
            more_than_table: number(&kept["more_than_table"])?,
            fare_a_unit: number(&kept["fare_a_unit"])?,
            part_of_speed: number(&kept["part_of_speed"])?,
            fuel_a_year: match fuel.is_null() {
                true => None,
                false => Some(number(fuel)?),
            },
        })
    }
}

impl Player {
    /// Takes up what the bot does since which version ([`BOT_VERSION`]), but for its sight.
    pub(super) fn play_as(&mut self, version: u32) {
        self.leaves_nothing = version >= 10;
        self.branches_off = version >= 11;
        self.stops_at_works = version >= 12;
        self.knows_makers = version >= 13;
        self.gains_fade = version >= 14;
        self.looks_outward = version >= 15;
    }

    /// The travellers of a station that it is told of: all, or with a person's sight those
    /// whom track of the company's takes where they want to go.
    pub(super) fn told_of(&self, station: usize) -> Vec<Travellers> {
        let mut all = self.session.travellers(station);
        if self.sight.is_none() {
            return all;
        }
        let places = self.session.station_places();
        let chain = |id: usize| {
            let place = places.iter().find(|place| place.station == id);
            place.map(|place| place.chain)
        };
        let here = chain(station);
        all.retain(|one| here.is_some() && one.stations.iter().any(|end| chain(*end) == here));
        all
    }

    /// Counts the houses round a station that was built at a town, as its preview does.
    pub(super) fn count_houses(&mut self, town: usize, station: usize) {
        let known = |sight: &super::Sight| sight.houses[town] != 0.0;
        if self.sight.as_ref().is_none_or(known) {
            return;
        }
        let stations = self.session.built_stations();
        let at = stations.iter().find(|one| one.id == station);
        let size = self.size_for(town, f64::INFINITY);
        let reach = at.and_then(|one| self.session.station_reach(one.at, size));
        if let (Some(sight), Some(reach)) = (&mut self.sight, reach) {
            sight.houses[town] = reach.houses as f64;
        }
    }

    /// The loads that should wait at a town for another, by the map alone.
    fn by_the_table(&self, sight: &Sight, from: usize, to: usize) -> f64 {
        let way = distance(self.towns[from].at, self.towns[to].at);
        let part = BY_WAY.iter().find(|(below, _)| way < *below);
        let part = part.map_or(FARTHER, |(_, part)| *part);
        sight.houses[from] * sight.houses[to] * part / 1_000.0
    }

    /// Those who should wait at a town for all that no track of its own joins with it.
    pub(super) fn travellers_by_the_map(&self, town: usize) -> Vec<Heading> {
        let Some(sight) = &self.sight else {
            return Vec::new();
        };
        let chains = self.chains();
        let others = (0..self.towns.len()).filter(|to| *to != town);
        let others = others.filter(|to| chains[town].is_none() || chains[*to] != chains[town]);
        let heads = others.map(|to| Heading {
            to,
            cargo: "Passengers".to_string(),
            loads: self.by_the_table(sight, town, to) * sight.more_than_table,
            fare: sight.fare_a_unit * self.away([town, to]),
        });
        heads.filter(|one| one.loads > 0.0).collect()
    }

    /// Reckons the travellers of the towns without a station again.
    pub(super) fn look_at_the_map(&mut self) {
        if self.sight.is_none() {
            return;
        }
        for town in 0..self.towns.len() {
            if self.towns[town].station.is_none() {
                self.towns[town].travellers = match self.towns[town].goods.is_empty() {
                    true => Vec::new(),
                    false => self.travellers_by_the_map(town),
                };
            }
        }
    }

    /// The speed that the table of a locomotive gives with so many cars on the level.
    fn speed_told(&self, locomotive: &str, cars: usize) -> f64 {
        let car = self.session.usual_cars().map_or(10.0, |cars| cars[0]);
        let reach = self.session.would_reach(locomotive, car * cars as f64, 0.0);
        reach.unwrap_or(1.0).round().max(1.0)
    }

    /// The minutes and the fuel of a train from one town straight to another, as somebody
    /// guesses them who has the tables and their own trains. None where it sees all.
    pub(super) fn run_guessed(
        &self,
        ends: [usize; 2],
        locomotive: &str,
        cars: usize,
    ) -> Option<(f64, f64)> {
        let sight = self.sight.as_ref()?;
        let speed = self.speed_told(locomotive, cars) * sight.part_of_speed;
        let minutes = self.away(ends) / (speed * UNITS_PER_MPH_MINUTE);
        let prices = self.session.prices();
        let upkeep = prices.and_then(|prices| Some(prices.locomotive(locomotive)?.upkeep));
        let fuel = sight.fuel_a_year.or(upkeep).unwrap_or(0.0);
        Some((minutes, fuel * minutes / MINUTES_A_YEAR))
    }

    /// Corrects its guesses at a year's end.
    pub(super) fn learn(&mut self) {
        if self.month() % 12 != 11 {
            return;
        }
        let Some(mut sight) = self.sight.clone() else {
            return;
        };
        self.learn_of_travellers(&mut sight);
        self.learn_of_trains(&mut sight);
        self.sight = Some(sight);
        // What it reckoned with last year's guesses.
        self.runs.borrow_mut().clear();
        self.rows.borrow_mut().lines.clear();
    }

    fn learn_of_travellers(&self, sight: &mut Sight) {
        let chains = self.chains();
        let (mut fares, mut ways, mut told, mut table) = (0.0, 0.0, 0.0, 0.0);
        for (town, one) in self.towns.iter().enumerate() {
            let Some(station) = one.station else {
                continue;
            };
            for one in self.told_of(station) {
                told += one.loads;
                if let Some(to) = self.town(&one.to).filter(|to| *to != town) {
                    fares += one.loads * one.fare;
                    ways += one.loads * self.away([town, to]);
                }
            }
            let joined = (0..self.towns.len())
                .filter(|to| *to != town && chains[town].is_some() && chains[*to] == chains[town]);
            table += joined
                .map(|to| self.by_the_table(sight, town, to))
                .sum::<f64>();
        }
        if ways > 0.0 {
            sight.fare_a_unit = fares / ways;
        }
        if told > 0.0 && table > 0.0 {
            sight.more_than_table = told / table;
        }
    }

    fn learn_of_trains(&self, sight: &mut Sight) {
        let trains = self.session.trains();
        let speeds: BTreeMap<usize, f64> = (trains.iter())
            .map(|one| {
                let consist = &one.consist;
                let speed = self.speed_told(&consist.locomotive, consist.car_count());
                (one.id, speed)
            })
            .collect();
        let now = self.now();
        let (mut way, mut by_table) = (0.0, 0.0);
        let trips = self.receipts().iter();
        for trip in trips.filter(|one| self.past.ticks + one.arrived_tick + 360 > now) {
            if let Some(speed) = speeds.get(&trip.train) {
                let ticks = trip.elapsed_ticks.saturating_sub(trip.dwell_ticks) as f64;
                way += trip.distance;
                by_table += ticks * MINUTES_A_YEAR / 360.0 * speed * UNITS_PER_MPH_MINUTE;
            }
        }
        if way > 0.0 && by_table > 0.0 {
            sight.part_of_speed = way / by_table;
        }
        // A save has no trips, and of each train its mean speed, stops and all.
        if self.of_a_save {
            let paces = trains.iter().filter_map(|one| {
                let pace = one.mean_speed.filter(|pace| *pace > 0.0)?;
                Some((pace, *speeds.get(&one.id)?))
            });
            let (paces, tables) = paces.fold((0.0, 0.0), |sum, one| (sum.0 + one.0, sum.1 + one.1));
            if tables > 0.0 {
                sight.part_of_speed = paces / tables;
            }
        }
        let books = self.session.books().filter(|_| !trains.is_empty());
        let fuel = books.and_then(|books| books.line(Line::Fuel, 0));
        if let Some(fuel) = fuel.filter(|fuel| *fuel < 0.0) {
            sight.fuel_a_year = Some(-fuel / trains.len() as f64);
        }
    }
}
