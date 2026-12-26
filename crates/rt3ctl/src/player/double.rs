//! Where the scripted player lays a second track (#427), by one declared rule that knows
//! nothing of a single scenario:
//!
//! - Each month it notes which trains wait for another, and where. That is a twelfth of a
//!   year each.
//! - Twice a year it adds up the last twelve months by lines, each from junction to
//!   junction. A train that would not have waited would have brought what a train brings on
//!   the mean.
//! - The line that would bring most for its price gets a second track, where that is, less
//!   its upkeep, as large a part of the price each year as a new line should bring, 12 %, and
//!   twice the price in the years that are left; and where the money is there beside what the
//!   goal asks for.
//! - Where the map limits how much track is laid it lays none: a piece that leads to another
//!   town is worth more than one beside another.

use std::collections::{BTreeMap, BTreeSet};

use super::Player;

/// The part of its price a second track should bring in a year, and how many times its
/// price in the years that are left, as an idle line that goes ([`super::idle`]).
const WORTH_A_YEAR: f64 = 0.12;
const WORTH_LAYING: f64 = 2.0;
/// The months that are looked at.
const MONTHS: u32 = 12;

impl Player {
    /// The month's look at the trains that wait.
    pub(super) fn note_who_waits(&mut self) {
        let month = self.session.month();
        let trains = self.session.trains();
        let waiting = trains.iter().filter(|train| train.waiting);
        let places = waiting.filter_map(|train| {
            let [x, z, _] = train.trip?.movement.position().1;
            Some((month, [x, z]))
        });
        let places: Vec<(u32, [f64; 2])> = places.collect();
        self.waits.extend(places);
        self.waits.retain(|(at, _)| at + MONTHS > month);
    }

    /// Lays a second track where it is worth it. `keep` is money for the goal.
    pub(super) fn lay_second_tracks(&mut self, left: f64, keep: f64) {
        let limited = self.session.track_left().is_some();
        if limited || self.session.month() < MONTHS || !self.session.month().is_multiple_of(6) {
            return;
        }
        for _ in 0..4 {
            if self.waits.is_empty() || !self.lay_a_second(left, keep) {
                return;
            }
        }
    }

    fn lay_a_second(&mut self, left: f64, keep: f64) -> bool {
        let count = self.services.len().max(1) as f64;
        let brought = self.services.iter().map(|one| self.brought(one));
        let mean = brought.sum::<f64>() / count;
        let pieces = self.session.pieces();
        let mut lines: BTreeMap<usize, (f64, BTreeSet<usize>)> = BTreeMap::new();
        for (_, at) in &self.waits {
            let Some((piece, _)) = pieces.nearest(*at, |_| true) else {
                continue;
            };
            let known = lines.values_mut().find(|(_, line)| line.contains(&piece));
            match known {
                Some((months, _)) => *months += 1.0,
                None => {
                    let line = pieces.line_through(piece, |_| false);
                    let first = *line.first().expect("the piece itself");
                    lines.insert(first, (1.0, line));
                }
            }
        }
        let spare = self.spare() - keep;
        let upkeep = self
            .session
            .prices()
            .map_or(0.0, |prices| prices.upkeep_per_year);
        // By a price a piece first: to ask about each line takes long.
        let rough = self.session.track_per_unit() * engine::bridge::PIECE;
        let gain = |months: f64, cost: f64| {
            let brings = months / f64::from(MONTHS) * mean - cost * upkeep;
            brings / cost.max(1.0)
        };
        let pays = |gain: f64| gain > WORTH_A_YEAR && gain * left > WORTH_LAYING;
        let mut found: Vec<_> = lines
            .into_values()
            .map(|(months, line)| (gain(months, rough * line.len() as f64), months, line))
            .filter(|(gain, ..)| pays(*gain))
            .collect();
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, months, line) in found {
            let stretches = pieces.stretches(&line);
            let Ok(said) = self.session.check_double(&stretches) else {
                continue;
            };
            if said.cost > spare || !pays(gain(months, said.cost)) {
                continue;
            }
            let order = engine::session::SessionOrder::DoubleTrack { stretches };
            if self.order(order).is_err() {
                continue;
            }
            self.note(format!(
                "laid a second track beside {} pieces, ${:.0}K",
                said.pieces,
                said.cost / 1e3
            ));
            self.waits.retain(|(_, at)| {
                let there = pieces.nearest(*at, |_| true);
                !there.is_some_and(|(piece, _)| line.contains(&piece))
            });
            return true;
        }
        false
    }
}
