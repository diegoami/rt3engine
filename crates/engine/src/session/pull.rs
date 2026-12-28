//! How the company's trains move in a game whose locomotives differ in pull (#413,
//! `docs/evidence/train-movement-v1.md`): the rails under their ways, what they take
//! along, the bills for fuel, breakdowns, and what a client is told of it. The rules are
//! [`crate::pull`]'s.

use super::fleet::{key, Key};
use super::quick::{HashMap, HashSet};
use super::*;
use crate::bridge::{point_at, BridgeKind};
use crate::effects::Concerns;
use crate::laying::Laying;
use crate::market::{USUAL_LINE, YEARS_KEPT};
use crate::pieces::Rails as Laid;
use crate::pull::{
    self, at_the_station, quicker, Haul, Load, Outside, Puller, Slopes, Stock, Trouble,
    MINUTES_A_MONTH, UNITS_PER_MPH_MINUTE,
};
use crate::rng::SplitMix64;
use crate::services::{Serves, Supply};

/// The trains' pull in a running game: a boot input and what follows from it.
#[derive(Debug, Clone)]
pub(super) struct Pulling {
    pub stock: Arc<Stock>,
    /// The rails of the company's track. They follow from it and are not in the digest.
    rails: Rails,
    /// Whether a train breaks down.
    draws: SplitMix64,
    /// What has gone wrong, the last first. A view, not in the digest.
    mishaps: Vec<Mishap>,
    /// How many broke down and how many crashed in each year. The same.
    by_year: BTreeMap<i32, [u32; 2]>,
}

/// A train that broke down or crashed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mishap {
    pub train: usize,
    pub crash: bool,
    pub tick: u64,
    /// The locomotive's catalogue name.
    pub locomotive: String,
}

/// The cars of the train a player who has not chosen is offered, declared.
const USUAL_CARS: usize = 4;

/// So many of them are kept.
const MISHAPS: usize = 25;

/// The rails under every path of the network, as they were laid one after another.
#[derive(Debug, Clone, Default)]
struct Rails {
    paths: Vec<(Vec<WorldPoint>, Laid)>,
    /// How high they lie at each point, and by the first path that has it.
    heights: HashMap<Key, (usize, f64)>,
    /// Each stretch between two points: its path, and from where to where on it.
    legs: HashMap<[Key; 2], (usize, f64, f64)>,
    /// Where trains are served on them, and with what.
    served: HashMap<Key, Supply>,
    /// How often one that stays was laid anew.
    relaid: u32,
}

impl Rails {
    /// Brings them up to date with the network. What was laid before the first path that
    /// changed stays, so they come out the same whatever was built and taken away since.
    fn follow(&mut self, network: &Network, world: &dyn crate::track::TrackWorld) {
        let paths = network.paths();
        let same = self.paths.iter().zip(paths);
        let same = same.take_while(|((old, _), new)| old == *new).count();
        if same < self.paths.len() {
            self.relaid += u32::from(same < paths.len());
            self.paths.truncate(same);
            self.heights.retain(|_, (path, _)| *path < same);
            self.legs.retain(|_, (path, ..)| *path < same);
        }
        for (index, points) in paths.iter().enumerate().skip(same) {
            let keys: Vec<Key> = points.iter().map(|[x, z]| key(&[*x, *z, 0.0])).collect();
            let joined = [keys.first(), keys.last()].map(|key| {
                let found = self.heights.get(key?);
                found.map(|(_, height)| *height)
            });
            let laid = match network.standing_lines().filter(|lines| index < lines.len()) {
                Some(lines) => Laid::standing(points, lines, index),
                None => network.rails(index, joined, world),
            };
            for (key, along) in keys.iter().zip(&laid.ends) {
                let height = laid.height(*along);
                self.heights.entry(*key).or_insert((index, height));
            }
            for (pair, ends) in keys.windows(2).zip(laid.ends.windows(2)) {
                for (ends_at, from, to) in [
                    ([pair[0], pair[1]], ends[0], ends[1]),
                    ([pair[1], pair[0]], ends[1], ends[0]),
                ] {
                    self.legs.entry(ends_at).or_insert((index, from, to));
                }
            }
            self.paths.push((points.clone(), laid));
        }
    }

    /// The slopes and bends of a way over them.
    fn under(&self, way: &Path) -> Arc<Under> {
        Arc::new(Under {
            slopes: self.slopes(way),
            served: self.served_on(way),
            points: way.points.clone(),
            laid: self.relaid,
        })
    }

    fn served_on(&self, way: &Path) -> Vec<(f64, Supply)> {
        let points = way.points.iter().zip(&way.cumulative);
        let there = points.map(|(point, along)| Some((*along, *self.served.get(&key(point))?)));
        there.flatten().collect()
    }

    /// What is under a way after track or ways have changed: as it was where neither did.
    fn follow_way(&self, known: &mut Arc<Under>, way: &Path) {
        if known.laid != self.relaid || known.points != way.points {
            *known = self.under(way);
            return;
        }
        let served = self.served_on(way);
        if known.served != served {
            *known = Arc::new(Under {
                slopes: known.slopes.clone(),
                served,
                points: known.points.clone(),
                laid: known.laid,
            });
        }
    }

    fn slopes(&self, way: &Path) -> Slopes {
        let ends = &way.cumulative;
        let legs: Vec<Option<(usize, f64, f64)>> = way
            .points
            .windows(2)
            .map(|pair| self.legs.get(&[key(&pair[0]), key(&pair[1])]).copied())
            .collect();
        let mut last = 0.0;
        Slopes::of(way.length(), |along| {
            let most = legs.len().saturating_sub(1);
            let leg = ends[1..].partition_point(|end| *end < along).min(most);
            let part = (along - ends[leg]) / (ends[leg + 1] - ends[leg]).max(f64::MIN_POSITIVE);
            let part = part.clamp(0.0, 1.0);
            let ([ax, az, _], [bx, bz, _]) = (way.points[leg], way.points[leg + 1]);
            let place = [ax + (bx - ax) * part, az + (bz - az) * part];
            let Some((path, from, to)) = legs[leg] else {
                return (place, last, 1.0);
            };
            let laid = &self.paths[path].1;
            let on = from + (to - from) * part;
            last = laid.height(on);
            (place, last, deck(laid.deck(on)))
        })
    }
}

/// What a bridge leaves of a train's speed (`0x005f3a50`).
fn deck(kind: Option<BridgeKind>) -> f64 {
    kind.map_or(1.0, BridgeKind::leaves)
}

/// How a train of the company's is pulled.
#[derive(Debug, Clone)]
pub(super) struct Pulled {
    pub haul: Haul,
    pub load: Load,
    pub way: Arc<Under>,
}

/// What a train's way is like.
#[derive(Debug)]
pub(super) struct Under {
    pub slopes: Slopes,
    /// How far along it trains are served, and with what.
    pub served: Vec<(f64, Supply)>,
    /// The way itself, and the rails it was measured on ([`Rails::relaid`]).
    points: Vec<[f64; 3]>,
    laid: u32,
}

/// Why a train goes as fast as it does, for a client.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pace {
    /// Miles an hour, now and at the most.
    pub speed: f64,
    pub top: f64,
    /// What it would reach on level, straight track with what it pulls, and what it can
    /// reach where it is.
    pub level: f64,
    pub reach: f64,
    /// The same without what bends and bridges take: by weight and slopes alone.
    pub pulled: f64,
    /// The part of its speed bends take here, and what a bridge leaves of it.
    pub bends: f64,
    pub deck: f64,
    /// What bad weather leaves of it.
    pub weather: f64,
    /// Tons, all of it.
    pub weight: f64,
    pub age: i32,
    /// What it takes along, from 0 to 1.
    pub water: f64,
    pub sand: f64,
    pub oil: f64,
    pub trouble: Option<Trouble>,
    /// It stands at a station on its way to take on what it lacks.
    pub served: bool,
}

/// The rules of a tick for the fleet.
pub(super) struct Rule<'a> {
    pub stock: &'a Stock,
    /// Steam, diesel, electric.
    pub outside: [Outside; 3],
    pub minutes: f64,
    pub month: u8,
    /// How far before the middle of its piece a train stands at a tower or a shed.
    pub short: f64,
}

impl<'a> Rule<'a> {
    pub fn puller(&self, locomotive: &str, bought: i32) -> Option<Puller<'a>> {
        let engine = self.stock.engine(locomotive)?;
        let outside = self.outside[engine.power as usize];
        Some(Puller {
            engine,
            age: outside.year - bought,
            outside,
        })
    }

    /// Miles an hour of units a tick, and back.
    pub fn mph(&self, speed: f64) -> f64 {
        speed / (UNITS_PER_MPH_MINUTE * self.minutes)
    }

    pub fn a_tick(&self, mph: f64) -> f64 {
        mph * UNITS_PER_MPH_MINUTE * self.minutes
    }
}

impl Session {
    /// Lets locomotives differ in pull, a boot input: in a game with several trains and
    /// the map's freight, before any order, or `None`.
    pub fn with_pull(mut self, stock: Stock) -> Option<Session> {
        if self.fleet.is_none() || self.carriage.is_none() {
            return None;
        }
        if !self.orders.is_empty() || self.tick != 0 {
            return None;
        }
        self.pulling = Some(Box::new(Pulling::of(Arc::new(stock), self.rules.seed)));
        self.boot_digest.take();
        Some(self)
    }

    /// Whether locomotives differ in pull in this game.
    pub fn has_pull(&self) -> bool {
        self.pulling.is_some()
    }

    /// The installation's locomotives and cars, in a game where they differ.
    pub fn stock(&self) -> Option<&Stock> {
        self.pulling.as_ref().map(|pulling| &*pulling.stock)
    }

    /// The minutes of a tick.
    fn minutes_a_tick(&self) -> f64 {
        MINUTES_A_MONTH / f64::from(self.rules.ticks_per_month)
    }

    fn year(&self) -> i32 {
        self.date().map_or(0, |date| date.year as i32)
    }

    /// What events do to the trains of each power now.
    fn outsides(&self) -> [Outside; 3] {
        let year = self.year();
        // The computer's trains, since they stop at towers of their own.
        let guest = self.guest.as_ref();
        let eased = guest.is_some_and(|guest| guest.served_apart);
        let quicker = if eased { pull::QUICKER } else { 1.0 };
        let weather = self.weather.as_ref().map_or(1.0, |weather| weather.slows());
        ["steam", "diesel", "electric"].map(|kind| {
            let Some(events) = &self.events else {
                return Outside {
                    kept: self.kept_at(),
                    acceleration: quicker,
                    eased,
                    weather,
                    ..Outside::of_year(year)
                };
            };
            let of = |key: &str| events.standing.factor(key, Concerns::COMPANY);
            let both = |what: &str| of(&format!("engine-{what}")) * of(&format!("{kind}-{what}"));
            let sum = |key: &str| events.standing.sum(key, true);
            Outside {
                year,
                power: both("power"),
                speed: both("speed"),
                acceleration: both("acceleration") * quicker,
                eased,
                weather,
                water: of("water-use"),
                sand: of("sand-use"),
                oil: of("oil-use"),
                reliability: sum("engine-reliability") + sum(&format!("{kind}-reliability")),
                // The original multiplies the two sums, so one alone does nothing.
                kept: self.kept_at(),
                fuel: f64::from(sum("fuel-cost")) * f64::from(sum(&format!("{kind}-fuel-cost"))),
            }
        })
    }

    /// The rules of this tick, in a game where locomotives differ in pull.
    pub(super) fn rule(&self) -> Option<Rule<'_>> {
        let pulling = self.pulling.as_ref()?;
        Some(Rule {
            stock: &pulling.stock,
            outside: self.outsides(),
            minutes: self.minutes_a_tick(),
            month: self.date().map_or(1, |date| date.month),
            short: if self.empties_go_on {
                crate::bridge::PIECE / 2.0
            } else {
                0.0
            },
        })
    }

    /// What pulls a locomotive's train now, if it was bought in a year.
    fn puller(&self, locomotive: &str, bought: i32) -> Option<Puller<'_>> {
        self.rule()?.puller(locomotive, bought)
    }

    /// Lays the rails anew where the track has changed. `stations` are where the company's
    /// stand on it.
    fn follow_track(&mut self, stations: HashSet<Key>) {
        let Some(mut pulling) = self.pulling.take() else {
            return;
        };
        let all = self.with_theirs(&self.network);
        let network = all.as_ref().unwrap_or(&self.network);
        pulling.rails.follow(network, &self.track_world());
        let mut served = HashMap::default();
        if self.stations_serve() {
            served.extend(stations.into_iter().map(|at| (at, Supply::ALL)));
        }
        let theirs = self.service_places_of_hosts();
        for (supply, [x, z]) in self.service_places().into_iter().chain(theirs) {
            let there: &mut Supply = served.entry(key(&[x, z, 0.0])).or_default();
            *there = there.and(supply);
        }
        pulling.rails.served = served;
        self.pulling = Some(pulling);
    }

    /// The slopes under every train's way, after ways or track have changed.
    pub(super) fn follow_ways(&mut self, only: Option<usize>, stations: HashSet<Key>) {
        if self.pulling.is_none() {
            return;
        }
        self.follow_track(stations);
        let (Some(pulling), Some(fleet)) = (&self.pulling, &mut self.fleet) else {
            return;
        };
        for train in fleet.all_mut() {
            if only.is_some_and(|only| only != train.id) {
                continue;
            }
            if let (Some(pulled), Some(trip)) = (&mut train.pulled, &train.trip) {
                pulling
                    .rails
                    .follow_way(&mut pulled.way, &trip.movement.path);
            }
        }
    }

    /// What is under a way, on the rails as they lie.
    pub(super) fn under(&self, way: &Path) -> Option<Arc<Under>> {
        let pulling = self.pulling.as_ref()?;
        Some(pulling.rails.under(way))
    }

    /// Where trains are served along a way, and with what.
    pub(super) fn served_along(&self, way: &Path) -> Option<Vec<(f64, Supply)>> {
        Some(self.pulling.as_ref()?.rails.served_on(way))
    }

    /// How far a train should run at the most from one tower or shed to the next, in units.
    pub(super) fn reach_of_train(&self, train: usize, serves: Serves) -> Option<f64> {
        let rule = self.rule()?;
        let train = self.fleet.as_ref()?.get(train)?;
        let pulled = train.pulled.as_ref()?;
        let puller = rule.puller(&train.consist.locomotive, pulled.haul.bought)?;
        let steepness = pulled.way.slopes.steepness();
        Some(pull::reach_of(&puller, serves, steepness) * crate::bridge::PIECE)
    }

    /// How a train that is bought now is pulled.
    pub(super) fn new_pulled(&self) -> Option<Pulled> {
        self.pulling.as_ref()?;
        Some(Pulled {
            haul: Haul::braking_over(self.fleet.as_ref()?.brakes_over(), self.year()),
            load: Load::default(),
            way: Arc::new(Under {
                slopes: Slopes::of(0.0, |_| ([0.0; 2], 0.0, 1.0)),
                served: Vec::new(),
                points: Vec::new(),
                laid: 0,
            }),
        })
    }

    /// What a train weighs with the cars it has aboard.
    pub(super) fn load_of(&self, locomotive: &str, aboard: &Aboard) -> Option<Load> {
        let (pulling, carriage) = (self.pulling.as_ref()?, self.carriage.as_ref()?);
        let engine = pulling.stock.engine(locomotive)?;
        let year = u32::try_from(self.year()).unwrap_or(0);
        let cars = carriage.cars_of(aboard);
        let cars = cars.map(|cargo| pulling.stock.car(cargo, year));
        let cars = cars.chain(pulling.stock.extra(aboard.extras, year));
        let others = carriage.cars_of(aboard).count() + aboard.extras.count();
        let seeder = pulling.stock.seeder(year);
        let cars = cars.chain(std::iter::repeat_n(seeder, self.seeders(others)));
        Some(Load {
            caboose: aboard.extras.caboose,
            ..Load::of(engine, cars, VEHICLE_SPACE)
        })
    }

    /// What there is to unload: nothing where nothing was put down, though before `trains` 8
    /// that took a train as long as beginning to.
    fn to_unload(&self, unloaded: Option<f64>) -> Option<f64> {
        unloaded.filter(|loads| !self.empties_go_on || *loads > 0.0)
    }

    /// How many of the ticks a train stands at a stop go to so many cars; `None` where it has
    /// nothing to put down and none to take.
    pub(super) fn ticks_to_load(&self, unloaded: Option<f64>, cars: usize) -> Option<u64> {
        let works = cars > 0 || self.to_unload(unloaded).is_some();
        works.then(|| self.ticks_for_more(0, cars))
    }

    /// How many ticks a train that waits at a stop needs for the cars it found there.
    pub(super) fn ticks_for_more(&self, had: usize, has: usize) -> u64 {
        let quicker = quicker(self.year());
        let work = at_the_station(None, has, quicker) - at_the_station(None, had, quicker);
        (work * self.dearness("load-unload-time") / self.minutes_a_tick()).round() as u64
    }

    /// How many ticks a train stands at a stop, where it put down so many loads, if it came
    /// there, and took on so many cars: as long as that takes, as its water, sand and oil take if they
    /// are low, and as long as it was told to. None for one that has nothing to do there.
    pub(super) fn stand(
        &self,
        haul: &mut Haul,
        unloaded: Option<f64>,
        cars: usize,
        told: u64,
    ) -> u64 {
        let minutes = self.minutes_a_tick();
        let quicker = quicker(self.year());
        let work = at_the_station(self.to_unload(unloaded), cars, quicker)
            * self.dearness("load-unload-time");
        let serves = self.stations_serve();
        let work = match serves {
            true => work.max(haul.wants_service(quicker)),
            false => work,
        };
        // What an order says is what it takes at the least; the usual five ticks say nothing in
        // a game where trains leave as soon as they can. One that came in has lost half of its
        // tick in the mean, since it gets to its stop within one and stands from the next.
        let (told, came) = if self.trains_leave && told <= DEFAULT_DWELL_TICKS {
            (0, unloaded.map_or(0.0, |_| 0.5))
        } else {
            (told, 0.0)
        };
        if self.empties_go_on && work == 0.0 && told == 0 {
            return 0;
        }
        let ticks = ((work / minutes - came).round() as u64).max(told).max(1);
        if serves {
            haul.serve(ticks as f64 * minutes, quicker);
        }
        ticks
    }

    /// The numbers breakdowns are drawn from.
    pub(super) fn draws(&self) -> Option<SplitMix64> {
        self.pulling.as_ref().map(|pulling| pulling.draws.clone())
    }

    pub(super) fn keep_draws(&mut self, draws: SplitMix64) {
        if let Some(pulling) = &mut self.pulling {
            pulling.draws = draws;
        }
    }

    /// Pays a bill for the trains and books it on its line.
    pub(super) fn pay_bill(&mut self, line: Line, dollars: f64) {
        if self.prices.is_none() || dollars == 0.0 {
            return;
        }
        self.player.cash -= dollars;
        self.player.costs += dollars;
        self.note_line(line, -dollars);
    }

    pub(super) fn note_mishap(&mut self, train: usize, crash: bool, locomotive: &str) {
        let tick = self.tick;
        let year = self.date().map(|date| date.year as i32);
        if let Some(pulling) = &mut self.pulling {
            if let Some(year) = year {
                pulling.by_year.entry(year).or_default()[usize::from(crash)] += 1;
            }
            let mishap = Mishap {
                train,
                crash,
                tick,
                locomotive: locomotive.to_string(),
            };
            pulling.mishaps.insert(0, mishap);
            pulling.mishaps.truncate(MISHAPS);
        }
    }

    /// The trains that broke down or crashed, the last first.
    pub fn mishaps(&self) -> &[Mishap] {
        let pulling = self.pulling.as_ref();
        pulling.map_or(&[], |pulling| &pulling.mishaps)
    }

    /// Why one of the company's trains goes as fast as it does.
    pub fn pace(&self, train: usize) -> Option<Pace> {
        let rule = self.rule()?;
        let train = self.fleet.as_ref()?.get(train)?;
        let (pulled, trip) = (train.pulled.as_ref()?, train.trip.as_ref()?);
        let haul = &pulled.haul;
        let puller = rule.puller(&train.consist.locomotive, haul.bought)?;
        let speed = rule.mph(trip.movement.speed);
        let head = trip.movement.distance;
        let reach = puller.reach(&pulled.load, &pulled.way.slopes, head, haul.sand > 0.0);
        let cars = pulled.load.weight() - puller.engine.weight;
        Some(Pace {
            speed,
            top: puller.engine.top_speed * puller.outside.speed,
            level: puller.on_a_grade(cars.max(0.0), 0.0),
            reach: reach.limit(speed) * puller.outside.weather,
            weather: puller.outside.weather,
            pulled: reach.pulled,
            bends: reach.bent(speed),
            deck: reach.deck,
            weight: pulled.load.weight(),
            age: puller.age,
            water: haul.water,
            sand: haul.sand,
            oil: haul.oil,
            trouble: haul.trouble,
            served: haul.is_served(),
        })
    }

    /// What a locomotive bought now would reach in the long run with so many tons of
    /// cars, on a slope that rises so much for each unit along.
    pub fn would_reach(&self, locomotive: &str, cars: f64, grade: f64) -> Option<f64> {
        let puller = self.puller(locomotive, self.year())?;
        Some(puller.on_a_grade(cars, grade))
    }

    /// The slopes and bends a line would have that is not laid yet, and its length. `None`
    /// in a game where locomotives do not differ.
    pub fn slopes_over(&self, line: &[WorldPoint]) -> Option<(Slopes, f64)> {
        self.slopes_laid(line, Laying::default())
    }

    /// The same of one laid in a way of its own.
    pub fn slopes_laid(&self, line: &[WorldPoint], laying: Laying) -> Option<(Slopes, f64)> {
        self.pulling.as_ref()?;
        let laid = Laid::over(line, [None; 2], &self.track_world_for(laying));
        let length = laid.ends.last().copied()?;
        let slopes = Slopes::of(length, |along| {
            let place = point_at(line, &laid.ends, along);
            (place, laid.height(along), deck(laid.deck(along)))
        });
        Some((slopes, length))
    }

    /// How a train with a locomotive so many years old, and cars of so many tons each,
    /// would go over slopes on its own: the minutes from rest to rest, and its fuel in
    /// dollars.
    pub fn would_run(
        &self,
        locomotive: &str,
        age: i32,
        cars: &[f64],
        (slopes, length): &(Slopes, f64),
    ) -> Option<(f64, f64)> {
        let puller = self.puller(locomotive, self.year() - age)?;
        let brakes_over = self.fleet.as_ref()?.brakes_over();
        let run = pull::would_run(&puller, brakes_over, cars, slopes, *length, VEHICLE_SPACE);
        Some(run)
    }

    /// What a car of goods weighs that is loaded now, and one of passengers.
    pub fn usual_cars(&self) -> Option<[f64; 2]> {
        let year = u32::try_from(self.year()).unwrap_or(0);
        Some(self.stock()?.usual_cars(year))
    }

    /// The minutes a train stands at a stop to put down so many loads and take on so many
    /// cars.
    pub fn work_at_a_stop(&self, unloaded: f64, cars: usize) -> f64 {
        let quicker = quicker(self.year());
        at_the_station(self.to_unload(Some(unloaded)), cars, quicker)
            * self.dearness("load-unload-time")
    }

    /// Of what is on sale, what a player who has not chosen is offered (declared): the one
    /// that costs least to own and to run for each trip over a usual line, by the rules of
    /// the game.
    pub fn sensible<'a>(&self, offers: &'a [Offer], cash: f64) -> Option<&'a Offer> {
        let Some([car, _]) = self.usual_cars() else {
            return crate::market::sensible(offers, cash);
        };
        // A level one with the usual number of cars.
        let line = (
            Slopes::of(USUAL_LINE, |along| ([along, 0.0], 0.0, 1.0)),
            USUAL_LINE,
        );
        let cars = [car; USUAL_CARS];
        let year = MINUTES_A_MONTH * 12.0;
        let trip = |offer: &Offer| {
            let run = self.would_run(&offer.name, 0, &cars, &line);
            let (minutes, fuel) = run.unwrap_or((year, 0.0));
            let minutes = minutes + self.work_at_a_stop(USUAL_CARS as f64, USUAL_CARS);
            let kept = offer.price / YEARS_KEPT + offer.upkeep * pull::mean_age(YEARS_KEPT as i32);
            kept * minutes / year + fuel
        };
        let payable = offers.iter().filter(|offer| offer.price <= cash);
        payable
            .min_by(|a, b| trip(a).total_cmp(&trip(b)))
            .or_else(|| offers.iter().min_by(|a, b| a.price.total_cmp(&b.price)))
    }

    /// The state in the digest's text.
    pub(super) fn write_pull(&self, out: &mut String) {
        if let Some(pulling) = &self.pulling {
            writeln!(out, "pull {:x}", pulling.draws.state).unwrap();
        }
    }
}

impl Pulling {
    fn of(stock: Arc<Stock>, seed: u64) -> Pulling {
        // Apart from the streams of the other models, which begin with the seed too.
        const APART: u64 = 0x7075_6c6c_0413_0001;
        Pulling {
            stock,
            rails: Rails::default(),
            draws: SplitMix64::new(seed ^ APART),
            mishaps: Vec::new(),
            by_year: BTreeMap::new(),
        }
    }

    /// How many trains broke down and how many crashed in each year.
    pub(super) fn mishaps_by_year(&self) -> &BTreeMap<i32, [u32; 2]> {
        &self.by_year
    }

    /// How far the numbers breakdowns are drawn from have come.
    pub fn drawn(&self) -> u64 {
        self.draws.state
    }

    /// The same before the first tick.
    pub fn restarted(&self, seed: u64) -> Pulling {
        Pulling::of(Arc::clone(&self.stock), seed)
    }
}
