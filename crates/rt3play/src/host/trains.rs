//! The company's trains as the window lists them, and what the list can be narrowed and
//! sorted by (#485). It reads the session and changes nothing.

use std::collections::BTreeMap;

use client_core::roster::{Carried, Power, Status, Train};
use engine::carriage::CargoLine;
use engine::session::{TrainStatus, Work};
use rt3_kit::typed::{self, plain_name};

use super::{capital, money, train_state, SessionHost};
use crate::railway::{CarView, TrainLook, TrainView};

/// The loads that lie at the stations, by their ids: goods, and passengers and mail that can
/// go somewhere. Asking for them all takes a while, so they are read some times a month and
/// only while the list is open.
#[derive(Default)]
pub(super) struct StationLoads {
    read: Option<(u64, usize)>,
    loads: BTreeMap<usize, [f64; 2]>,
    /// The goods in words, those there are most of first.
    goods: BTreeMap<usize, String>,
    /// All that lies there by its name, what there is most of first.
    waits: BTreeMap<usize, Vec<String>>,
}

/// So many ticks what was read holds.
const FRESH: u64 = 10;

impl SessionHost {
    /// Reads what lies at the stations, while their list is open.
    pub fn read_stations(&mut self, open: bool) {
        if !open || !self.session.has_freight() {
            self.station_loads = StationLoads::default();
            return;
        }
        let key = (
            self.session.tick() / FRESH,
            self.session.built_stations().len(),
        );
        if self.station_loads.read == Some(key) {
            return;
        }
        let parts = self.session.station_parts();
        let chain = |id: usize| {
            let part = parts.iter().find(|(station, _)| *station == id);
            part.map(|(_, part)| *part)
        };
        let mut words = BTreeMap::new();
        let mut waits = BTreeMap::new();
        let loads = self.session.built_stations().iter().map(|station| {
            let id = station.id;
            let mut goods = self.session.goods(id);
            goods.retain(|one| one.loads >= 0.05);
            goods.sort_by(|a, b| b.loads.total_cmp(&a.loads));
            let named = goods.iter().map(|one| {
                let name = plain_name(&one.cargo).to_lowercase();
                format!("{:.1} {name}", one.loads).replace(".0 ", " ")
            });
            words.insert(id, named.collect::<Vec<_>>().join(", "));
            let lies = goods
                .iter()
                .map(|one| (one.loads, plain_name(&one.cargo).to_string()));
            let mut lies: Vec<(f64, String)> = lies.collect();
            // The sum of nothing is written with a minus.
            let goods = goods.iter().map(|one| one.loads).sum::<f64>() + 0.0;
            let own = chain(id);
            let mut people = self.session.travellers(id);
            people.retain(|one| own.is_some() && one.stations.iter().any(|to| chain(*to) == own));
            for one in &people {
                let name = plain_name(&one.cargo);
                match lies.iter_mut().find(|(_, known)| known == name) {
                    Some((loads, _)) => *loads += one.loads,
                    None => lies.push((one.loads, name.to_string())),
                }
            }
            lies.retain(|(loads, _)| *loads >= 0.05);
            lies.sort_by(|(a, _), (b, _)| b.total_cmp(a));
            waits.insert(id, lies.into_iter().map(|(_, name)| name).collect());
            let people = people.iter().map(|one| one.loads).sum::<f64>() + 0.0;
            (id, [goods, people])
        });
        let loads = loads.collect();
        self.station_loads = StationLoads {
            read: Some(key),
            loads,
            goods: words,
            waits,
        };
    }

    /// The goods that lie at a station, in words, while it is read what lies there.
    pub(super) fn station_goods(&self, id: usize) -> Option<String> {
        self.station_loads.goods.get(&id).cloned()
    }

    pub(super) fn station_waits(&self, id: usize) -> Vec<String> {
        self.station_loads
            .waits
            .get(&id)
            .cloned()
            .unwrap_or_default()
    }

    pub(super) fn station_loads(&self, id: usize) -> Option<[f64; 2]> {
        self.station_loads.loads.get(&id).copied()
    }

    /// The rows of the trains' list.
    pub(super) fn train_views(&self) -> Vec<TrainView> {
        let shown = self.player_train();
        let view = |train: TrainStatus| {
            let aboard = self.session.aboard_train(train.id);
            TrainView {
                id: train.id,
                state: capital(&train_state(&self.session, &train)),
                load: self.load_words(&train, &aboard),
                earned: match train.last {
                    Some(trip) => format!("last trip {}", money(trip.fare)),
                    None => "no trip yet".to_string(),
                },
                shown: Some(train.id) == shown,
                facts: self.facts(&train, &aboard),
                look: self.look_of(&train),
            }
        };
        self.session.trains().into_iter().map(view).collect()
    }

    /// What its row draws.
    fn look_of(&self, train: &TrainStatus) -> TrainLook {
        let session = &self.session;
        let stops = train.route.map_or(&[][..], |(_, plan)| &plan.stops);
        let mut look = TrainLook {
            locomotive: train.consist.locomotive.clone(),
            title: self.engine_title(&train.consist.locomotive),
            year: session.date().map_or(1850, |date| date.year as i32),
            // The way ends where it began.
            stops: match stops {
                [first, .., last] if first.station.slot == last.station.slot => stops.len() - 1,
                _ => stops.len(),
            },
            ..TrainLook::default()
        };
        look.name = session.train_name(train.id).map(str::to_string);
        look.priority = train.priority;
        look.age = train.haul.map(|haul| (look.year - haul.bought).max(0));
        let cars = session.cars_aboard(train.id).into_iter();
        let cars = cars.map(|car| CarView {
            cargo: plain_name(&car.cargo).to_string(),
            loads: car.loads,
            worth: car.dollars,
        });
        look.cars = cars.collect();
        let pace = session.pace(train.id);
        look.speed = pace.as_ref().map(|pace| [pace.speed, pace.top]);
        let Some(trip) = train.trip else {
            look.place = match stops.last() {
                Some(stop) => self.short_name(&stop.station.label),
                None => "No stops yet".to_string(),
            };
            return look;
        };
        let stands = trip.stops.last().filter(|stop| stop.departure.is_none());
        let next = trip.stops.len() - usize::from(stands.is_some());
        let plan = &trip.schedule.stops;
        let name = |at: usize| {
            plan.get(at)
                .map(|stop| self.short_name(&stop.station.label))
        };
        look.place = name(next).unwrap_or_default();
        // After the last stop comes the second: the trip begins where it ended.
        look.after = name(next + 1)
            .or_else(|| name(1))
            .filter(|_| plan.len() > 1);
        look.way = match (stands, plan.get(next)) {
            (Some(_), _) => Some(1.0),
            (None, Some(to)) if next > 0 => {
                let from = plan[next - 1].distance.max(trip.start_distance);
                let all = (to.distance - from).max(1.0);
                Some(((trip.movement.distance - from) / all).clamp(0.0, 1.0))
            }
            _ => None,
        };
        let trouble = train.haul.is_some_and(|haul| haul.trouble.is_some());
        let served = pace.is_some_and(|pace| pace.served);
        look.doing = match stands {
            _ if trouble => Some("Broken down".to_string()),
            _ if train.waiting => Some("Waiting for the track to clear".to_string()),
            Some(stop) if train.waits_for_cars => {
                let least = train.least.map_or(0, |least| least.at(stop.slot));
                Some(format!("Waiting for cars, {} of {least}", train.loaded))
            }
            Some(_) => Some(
                match train.work {
                    Some(Work::Unloading) => "Unloading",
                    Some(Work::Loading) => "Loading",
                    None => "At the station",
                }
                .to_string(),
            ),
            None if train.stopped => Some("Stopped".to_string()),
            None if served => Some("Servicing".to_string()),
            None => None,
        };
        look
    }

    fn load_words(&self, train: &TrainStatus, aboard: &[CargoLine]) -> String {
        let loads: f64 = aboard.iter().map(|line| line.loads).sum();
        match (self.session.has_freight(), aboard) {
            (false, _) => match train.consist.cars.len() {
                1 => "1 car".to_string(),
                cars => format!("{cars} cars"),
            },
            (true, []) => "empty".to_string(),
            (true, [line]) => format!("{loads:.1} {}", plain_name(&line.cargo)),
            (true, _) => format!("{loads:.1} loads"),
        }
    }

    /// `None` in a game that does not tell locomotives apart.
    fn power(&self, locomotive: &str) -> Option<Power> {
        let engine = self.session.stock()?.engine(locomotive)?;
        Some(power(engine.power))
    }

    fn facts(&self, train: &TrainStatus, aboard: &[CargoLine]) -> Train {
        // Nothing aboard: what it brought last.
        let lines = match (aboard, train.last) {
            ([], Some(trip)) => &trip.cargo,
            _ => aboard,
        };
        let mut cargo: Vec<Carried> = Vec::new();
        for line in lines.iter().filter(|line| line.loads > 0.0) {
            if cargo.iter().all(|one| one.name != plain_name(&line.cargo)) {
                cargo.push(Carried {
                    name: plain_name(&line.cargo).to_string(),
                    express: self.session.is_express(&line.cargo),
                });
            }
        }
        // It goes back to its first stop, which is no other station for that.
        let mut stops: Vec<(usize, String)> = Vec::new();
        for stop in train.route.iter().flat_map(|(_, plan)| &plan.stops) {
            if stops.iter().all(|(id, _)| *id != stop.station.slot) {
                stops.push((stop.station.slot, self.short_name(&stop.station.label)));
            }
        }
        Train {
            id: train.id,
            status: status(train),
            stops,
            cargo,
            loads: aboard.iter().map(|line| line.loads).sum(),
            cars: train.consist.cars.len(),
            paid: train.last.map(|trip| trip.fare),
            profit: train
                .operating
                .filter(|_| self.session.prices().is_some() && self.session.date().is_some())
                .map(|account| account.profit()),
            locomotive: self.engine_title(&train.consist.locomotive),
            power: self.power(&train.consist.locomotive),
            bought: train.haul.map(|haul| haul.bought),
        }
    }
}

/// What drives a locomotive of the catalogue: `.lco` at 67
/// (`docs/evidence/locomotives-on-sale-v1.md`).
fn power(power: typed::Power) -> Power {
    match power {
        typed::Power::Steam => Power::Steam,
        typed::Power::Diesel => Power::Diesel,
        typed::Power::Electric => Power::Electric,
    }
}

/// What a train is doing, as [`train_state`] says it, and whether it broke down.
fn status(train: &TrainStatus) -> Status {
    if train.route.is_none() {
        return Status::NoStops;
    }
    if train.haul.is_some_and(|haul| haul.trouble.is_some()) {
        return Status::BrokenDown;
    }
    if train.waiting || train.stopped || train.waits_for_cars {
        return Status::Waiting;
    }
    match train.trip.map(|trip| trip.stops.last()) {
        // Between two trips it is where the last one ended.
        None => Status::AtStop,
        Some(Some(last)) if last.departure.is_none() => Status::AtStop,
        Some(_) => Status::Running,
    }
}
