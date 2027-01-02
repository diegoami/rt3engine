//! Famous trains (#764, `docs/evidence/famous-trains-v1.md`): one that beats its company's
//! record of speed gets a name, and passengers who board it pay a fifth more from then on.

use super::*;
use crate::rng::SplitMix64;

/// A record is never lower than this, in miles an hour (`0x004286e3`).
const LEAST_RECORD: f64 = 10.0;
/// By how much it has to be beaten, below [`FAST`] and from there on (`0x004ae6b3`).
const BEATEN_BY: [f64; 2] = [5.0, 10.0];
const FAST: f64 = 100.0;
/// The words of `RT3.lng` 281 to 285 (`0x00621aa8`).
const WORDS: [&str; 5] = ["Bullet", "Zephyr", "Rocket", "Cannonball", "Flyer"];

/// A train that has set a record, as the player is told of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Fame {
    pub train: usize,
    pub tick: u64,
    /// Its mean speed on that leg, in miles an hour: the record now.
    pub speed: f64,
    pub name: String,
}

/// The mean speed of a train since it last came to a stop: the sum of its speeds, and of how
/// many ticks. Those in which it stood are not counted.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Mean {
    pub sum: f64,
    pub ticks: u32,
}

impl Mean {
    pub fn add(&mut self, speed: f64) {
        self.sum += speed;
        self.ticks += 1;
    }

    pub fn speed(&self) -> Option<f64> {
        (self.ticks > 0).then(|| self.sum / f64::from(self.ticks))
    }
}

/// Whether a mean speed is a new record against the one that stands.
fn beats(speed: f64, record: f64) -> bool {
    speed - record > BEATEN_BY[usize::from(record >= FAST)]
}

impl Session {
    /// The record a company begins with: half the top speed of the fastest locomotive of the
    /// day it is founded. What the scenario's events have put on sale does not count.
    pub(super) fn first_record(&self) -> f64 {
        let offers = self.trade.as_ref().zip(self.date()).map(|(trade, date)| {
            let when = (date.year, date.month);
            trade.market.on_sale_to(true, when, &Effects::default())
        });
        let speeds = offers.into_iter().flatten().map(|offer| offer.top_speed);
        (speeds.fold(0.0, f64::max) / 2.0).max(LEAST_RECORD)
    }

    /// What a train that comes to a stop at such a mean speed is called from now on, or `None`
    /// where it is no record. Only one with a car of passengers, mail or troops sets one, and
    /// none does on a map with the slow date.
    pub(super) fn new_fame(
        &self,
        train: usize,
        (speed, record): (f64, f64),
        aboard: &Aboard,
        trip: &Train,
    ) -> Option<Fame> {
        let carriage = self.carriage.as_ref()?;
        if !beats(speed, record) || !carriage.has_an_express_car(aboard) || carriage.has_slow_date()
        {
            return None;
        }
        let stop = trip.stops.last()?;
        let [x, z, _] = trip.movement.position().1;
        let town = carriage.nearest_town([x, z]);
        let town = town.unwrap_or_else(|| stop.station.clone());
        // Declared: the word is drawn from the game's seed, the tick and the train.
        let seed = self.rules.seed ^ self.tick.rotate_left(20) ^ (train as u64).rotate_left(44);
        let word = SplitMix64::new(seed).between(0, WORDS.len() as i32 - 1);
        // One that the player has named keeps that name.
        let given = self.names.trains.get(train).map(str::to_string);
        let name = given.unwrap_or_else(|| format!("{town} {}", WORDS[word as usize]));
        Some(Fame {
            train,
            tick: self.tick,
            speed,
            name: name.chars().take(names::LONGEST_NAME).collect(),
        })
    }

    /// The company's record of speed in miles an hour, in a game that knows them. It is there
    /// from the first tick on.
    pub fn speed_record(&self) -> Option<f64> {
        self.fleet.as_ref()?.record()
    }

    /// The records that the company's trains have set, the last one last. A view.
    pub fn fames(&self) -> &[Fame] {
        self.fleet.as_ref().map_or(&[], Fleet::fames)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_is_beaten_by_five_miles_an_hour_and_by_ten_from_a_hundred_on() {
        assert!(!beats(24.0, 20.0) && !beats(25.0, 20.0));
        assert!(beats(25.2, 20.0));
        assert!(beats(105.0, 99.9) && !beats(109.0, 100.0) && beats(110.5, 100.0));
    }

    #[test]
    fn a_mean_goes_by_time() {
        let mut mean = Mean::default();
        assert_eq!(mean.speed(), None);
        [10.0, 20.0, 60.0].into_iter().for_each(|one| mean.add(one));
        assert_eq!(mean.speed(), Some(30.0));
    }
}
