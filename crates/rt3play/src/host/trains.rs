//! The company's trains as the window lists them, and what the list can be narrowed and
//! sorted by (#485). It reads the session and changes nothing.

use client_core::roster::{Carried, Power, Status, Train};
use engine::carriage::CargoLine;
use engine::session::TrainStatus;
use rt3_kit::typed::{self, plain_name};

use super::{capital, money, short_label, train_state, SessionHost};
use crate::railway::TrainView;

impl SessionHost {
    /// The rows of the trains' list.
    pub(super) fn train_views(&self) -> Vec<TrainView> {
        let shown = self.player_train();
        let view = |train: TrainStatus| {
            let aboard = self.session.aboard_train(train.id);
            TrainView {
                id: train.id,
                state: capital(&train_state(&train)),
                load: self.load_words(&train, &aboard),
                earned: match train.last {
                    Some(trip) => format!("last trip {}", money(trip.fare)),
                    None => "no trip yet".to_string(),
                },
                shown: Some(train.id) == shown,
                facts: self.facts(&train, &aboard),
            }
        };
        self.session.trains().into_iter().map(view).collect()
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
                stops.push((stop.station.slot, short_label(&stop.station.label)));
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
    if train.waiting || train.waits_for_cars {
        return Status::Waiting;
    }
    match train.trip.map(|trip| trip.stops.last()) {
        // Between two trips it is where the last one ended.
        None => Status::AtStop,
        Some(Some(last)) if last.departure.is_none() => Status::AtStop,
        Some(_) => Status::Running,
    }
}
