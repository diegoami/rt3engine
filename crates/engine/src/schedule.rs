//! Declared stations, consists and schedules (milestone 6, claim C3).
//!
//! The original's station naming, train composition and timetable data are not
//! recovered, so this module composes the types that are decoded — typed
//! locomotive/car descriptors and station-DB record slots — under a **declared
//! schedule model**. Every rule and divergence is recorded in
//! `docs/evidence/schedule-v1.md`.
//!
//! A consist is built from a parsed [`Locomotive`] and parsed [`CarType`]
//! records. A station is a station-DB record slot plus a declared label; the
//! record's own name and position are still open, so the label and the path
//! distance are declared by the caller. A run stops at every scheduled stop in
//! order, dwells a declared number of ticks, and then departs under the
//! movement model in [`crate::movement`].

use rt3_kit::fixed::FixedBlobCollection;
use rt3_kit::typed::{CarType, Locomotive};

use crate::movement::{Movement, Path};

/// Declared dwell at the origin and at intermediate stops.
pub const DEFAULT_DWELL_TICKS: u64 = 5;

/// A consist assembled from typed catalogue records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Consist {
    /// Locomotive descriptor name.
    pub locomotive: String,
    /// Car descriptor display names, in train order.
    pub cars: Vec<String>,
}

impl Consist {
    /// Builds a consist from a parsed locomotive and parsed car records.
    pub fn new(locomotive: &Locomotive, cars: &[CarType]) -> Consist {
        Consist {
            locomotive: locomotive.name.clone(),
            cars: cars.iter().map(|car| car.display_name.clone()).collect(),
        }
    }

    /// Number of cars in the consist.
    pub fn car_count(&self) -> usize {
        self.cars.len()
    }
}

/// A station-DB record slot with a declared label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Station {
    pub slot: usize,
    pub label: String,
}

impl Station {
    /// References an existing station-DB record by slot.
    ///
    /// The label is declared: the record's own name is not decoded.
    pub fn from_record(
        stations: &FixedBlobCollection,
        slot: usize,
        label: impl Into<String>,
    ) -> Option<Station> {
        stations.records.get(slot)?;
        Some(Station {
            slot,
            label: label.into(),
        })
    }
}

/// One scheduled stop at an absolute distance along the path.
#[derive(Debug, Clone, PartialEq)]
pub struct Stop {
    pub station: Station,
    /// Distance from the path start, in track-world units.
    pub distance: f64,
    /// Ticks spent at rest before departure; ignored at the final stop.
    pub dwell_ticks: u64,
}

/// An ordered schedule for one path.
#[derive(Debug, Clone, PartialEq)]
pub struct Schedule {
    pub stops: Vec<Stop>,
}

impl Schedule {
    /// Validates a schedule: at least two strictly increasing stops, the first
    /// at the path start and the last at the path end, all within the path.
    pub fn new(stops: Vec<Stop>, path_length: f64) -> Option<Schedule> {
        if stops.len() < 2 || !path_length.is_finite() || path_length <= 0.0 {
            return None;
        }
        let mut previous = None;
        for stop in &stops {
            if !stop.distance.is_finite() || stop.distance < 0.0 || stop.distance > path_length {
                return None;
            }
            if previous.is_some_and(|value| stop.distance <= value) {
                return None;
            }
            previous = Some(stop.distance);
        }
        if stops[0].distance != 0.0 || (stops.last()?.distance - path_length).abs() > 1e-6 {
            return None;
        }
        Some(Schedule { stops })
    }

    /// A two-stop schedule between two station-DB records.
    ///
    /// The stops sit at the declared path start and end; the station labels
    /// and those distances are declared, not decoded from the records.
    pub fn between(
        stations: &FixedBlobCollection,
        from_slot: usize,
        from_label: &str,
        to_slot: usize,
        to_label: &str,
        path_length: f64,
    ) -> Option<Schedule> {
        let from = Station::from_record(stations, from_slot, from_label)?;
        let to = Station::from_record(stations, to_slot, to_label)?;
        Schedule::new(
            vec![
                Stop {
                    station: from,
                    distance: 0.0,
                    dwell_ticks: DEFAULT_DWELL_TICKS,
                },
                Stop {
                    station: to,
                    distance: path_length,
                    dwell_ticks: 0,
                },
            ],
            path_length,
        )
    }
}

/// One completed stop in a run.
#[derive(Debug, Clone, PartialEq)]
pub struct StopRecord {
    pub stop: usize,
    pub slot: usize,
    pub station: String,
    pub distance: f64,
    pub arrival: u64,
    pub departure: Option<u64>,
}

/// A consist executing a schedule over one path.
#[derive(Debug, Clone, PartialEq)]
pub struct Train {
    pub consist: Consist,
    pub schedule: Schedule,
    pub movement: Movement,
    next_stop: usize,
    dwell_remaining: u64,
    /// Stops reached so far, in order.
    pub stops: Vec<StopRecord>,
    /// The distance along the path the trip began at: 0 for a trip from the
    /// first station, more for one placed at a saved position
    /// ([`Train::starting_at`]).
    pub start_distance: f64,
}

impl Train {
    /// The schedule cursor and remaining dwell ticks for session verification.
    pub(crate) fn schedule_progress(&self) -> (usize, u64) {
        (self.next_stop, self.dwell_remaining)
    }

    /// Places the consist at the first station on `path`.
    pub fn new(consist: Consist, schedule: Schedule, path: Path) -> Option<Train> {
        let mut schedule = Schedule::new(schedule.stops.clone(), path.length())?;
        // The endpoint tolerance accepts a final stop within a millionth of
        // the path end; normalize it so the run reaches the exact path end.
        schedule.stops.last_mut()?.distance = path.length();
        let first = &schedule.stops[0];
        let mut stops = vec![StopRecord {
            stop: 0,
            slot: first.station.slot,
            station: first.station.label.clone(),
            distance: first.distance,
            arrival: 0,
            departure: None,
        }];
        if first.dwell_ticks == 0 {
            stops[0].departure = Some(0);
        }
        Some(Train {
            consist,
            movement: Movement::new(path),
            dwell_remaining: first.dwell_ticks,
            next_stop: 1,
            stops,
            schedule,
            start_distance: 0.0,
        })
    }

    /// Places the consist at `distance` along `path`, at rest, on its way to
    /// the next stop beyond it.
    ///
    /// At 0 this is [`Train::new`]. At a stop's distance the consist has just
    /// arrived there, with that stop's dwell. Anywhere else no stop has been
    /// reached, so the stop log starts empty. `None` when `distance` is not on
    /// the path or the consist would already be at the last stop.
    pub fn starting_at(
        consist: Consist,
        schedule: Schedule,
        path: Path,
        distance: f64,
    ) -> Option<Train> {
        const TOLERANCE: f64 = 1e-9;
        if !distance.is_finite() || distance < 0.0 || distance > path.length() {
            return None;
        }
        let mut train = Train::new(consist, schedule, path)?;
        if distance <= TOLERANCE {
            return Some(train);
        }
        let stops = &train.schedule.stops;
        let next = stops
            .iter()
            .position(|stop| stop.distance > distance + TOLERANCE)?;
        let arrived = next
            .checked_sub(1)
            .filter(|&index| (stops[index].distance - distance).abs() <= TOLERANCE);
        train.stops.clear();
        train.dwell_remaining = 0;
        if let Some(index) = arrived {
            let stop = &stops[index];
            let mut record = StopRecord {
                stop: index,
                slot: stop.station.slot,
                station: stop.station.label.clone(),
                distance: stop.distance,
                arrival: 0,
                departure: None,
            };
            if stop.dwell_ticks == 0 {
                record.departure = Some(0);
            }
            train.dwell_remaining = stop.dwell_ticks;
            train.stops.push(record);
        }
        train.next_stop = next;
        train.movement.distance = distance;
        train.start_distance = distance;
        Some(train)
    }

    /// Whether the train stands at a stop.
    pub fn dwelling(&self) -> bool {
        self.dwell_remaining > 0
    }

    /// Where the next step leaves the head, if nothing is in its way.
    pub(crate) fn next_distance(&self) -> f64 {
        if self.finished() || self.dwelling() {
            return self.movement.distance;
        }
        let target = self.schedule.stops[self.next_stop].distance;
        self.movement.next_until(target).0
    }

    /// How far along the path the stop is that the train is running to; `None` where it
    /// stands at one or has come to the last.
    pub(crate) fn next_stop_at(&self) -> Option<f64> {
        (!self.dwelling() && !self.finished()).then(|| self.schedule.stops[self.next_stop].distance)
    }

    /// Lets a train that stands at a stop stand for so many ticks more.
    pub(crate) fn stand_for(&mut self, ticks: u64) {
        if self.dwelling() {
            self.dwell_remaining = ticks.max(1);
        }
    }

    /// Lets a train that stands at a stop go on from there with the next tick.
    pub(crate) fn go_on(&mut self) {
        if self.dwelling() {
            self.dwell_remaining = 0;
            if let Some(record) = self.stops.last_mut() {
                record.departure = Some(self.movement.tick);
            }
        }
    }

    /// Runs on for a part of a tick and stops at `distance`, off its stops.
    pub(crate) fn halt(&mut self, distance: f64) {
        self.movement.distance = distance;
        self.movement.speed = 0.0;
        self.movement.tick += 1;
    }

    /// The same trip over a way laid anew, with its head at `distance` of it.
    /// What it has run and the stops it has made stay.
    pub(crate) fn laid_again(&self, schedule: Schedule, path: Path, distance: f64) -> Train {
        let run = self.movement.distance - self.start_distance;
        Train {
            consist: self.consist.clone(),
            schedule,
            movement: Movement {
                path,
                distance,
                ..self.movement.clone()
            },
            stops: self.stops.clone(),
            start_distance: distance - run,
            ..*self
        }
    }

    /// A new trip from where the train is, at its speed: `distance` along
    /// `path`, before the stop `to` of `schedule`.
    pub(crate) fn sent_on(
        &self,
        schedule: Schedule,
        path: Path,
        distance: f64,
        to: usize,
    ) -> Train {
        Train {
            next_stop: to,
            dwell_remaining: 0,
            stops: Vec::new(),
            start_distance: distance,
            movement: Movement {
                tick: 0,
                ..self.laid_again(schedule.clone(), path, distance).movement
            },
            consist: self.consist.clone(),
            schedule,
        }
    }

    /// A trip that stands at its first stop, given a stretch of line behind it:
    /// `start` along `path`.
    pub(crate) fn set_back(mut self, schedule: Schedule, path: Path, start: f64) -> Train {
        for stop in &mut self.stops {
            stop.distance = start;
        }
        self.schedule = schedule;
        self.movement.path = path;
        self.movement.distance = start;
        self.start_distance = start;
        self
    }

    /// True once the consist has reached the final station.
    pub fn finished(&self) -> bool {
        self.next_stop >= self.schedule.stops.len()
    }

    /// Advances the run by one tick: dwell, travel, arrival and departure.
    pub fn step(&mut self) {
        if self.finished() {
            return;
        }
        if self.dwell_remaining > 0 {
            self.dwell_remaining -= 1;
            self.movement.wait();
            if self.dwell_remaining == 0 {
                if let Some(record) = self.stops.last_mut() {
                    record.departure = Some(self.movement.tick);
                }
            }
            return;
        }

        let target = self.schedule.stops[self.next_stop].distance;
        self.movement.step_until(target);
        self.arrive(target);
    }

    /// Advances the run by one tick to a distance and a speed that were worked out
    /// elsewhere, on the way to the next stop.
    pub(crate) fn step_to(&mut self, (distance, speed): (f64, f64)) {
        if self.finished() || self.dwelling() {
            self.step();
            return;
        }
        let target = self.schedule.stops[self.next_stop].distance;
        self.movement.distance = distance.min(target);
        self.movement.speed = if distance >= target { 0.0 } else { speed };
        self.movement.tick += 1;
        self.arrive(target);
    }

    /// Notes that the train has come to its next stop, if it stands there.
    fn arrive(&mut self, target: f64) {
        if self.movement.distance >= target - 1e-9 && self.movement.speed == 0.0 {
            let stop = &self.schedule.stops[self.next_stop];
            self.stops.push(StopRecord {
                stop: self.next_stop,
                slot: stop.station.slot,
                station: stop.station.label.clone(),
                distance: stop.distance,
                arrival: self.movement.tick,
                departure: None,
            });
            self.next_stop += 1;
            if self.next_stop < self.schedule.stops.len() {
                if stop.dwell_ticks == 0 {
                    if let Some(record) = self.stops.last_mut() {
                        record.departure = Some(self.movement.tick);
                    }
                } else {
                    self.dwell_remaining = stop.dwell_ticks;
                }
            }
        }
    }

    /// One fixed-order JSON line per reached stop.
    pub fn dump_lines(&self) -> Vec<String> {
        self.stops
            .iter()
            .map(|record| {
                format!(
                    "{{\"stop\":{},\"slot\":{},\"station\":\"{}\",\"distance\":{:.3},\
                     \"arrival\":{},\"departure\":{}}}",
                    record.stop,
                    record.slot,
                    json_escape(&record.station),
                    record.distance,
                    record.arrival,
                    match record.departure {
                        Some(tick) => tick.to_string(),
                        None => "null".to_string(),
                    }
                )
            })
            .collect()
    }
}

fn json_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            control if control.is_control() => out.push(' '),
            other => out.push(other),
        }
    }
    out
}
