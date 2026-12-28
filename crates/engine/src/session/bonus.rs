//! What a city offers to the first railroad that connects it with another
//! (`docs/evidence/city-bonus-v1.md`). Every map of the original has it but those with the
//! slow date.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use rt3_kit::companies::Line;

use super::events::Voice;
use super::{ScenarioDate, Session};
use crate::rng::SplitMix64;

/// The rules of these offers, by their number in a game's boot. No new game has them yet: they
/// wait for the games that are played by the rules before.
pub const CITY_BONUS_VERSION: u32 = 1;

/// A stream of its own, so that the offers say nothing of the seed's other draws.
const STREAM: u64 = 0x6369_7479_626f_6e31;
/// An offer is a whole number of these.
const STEP: i64 = 100_000;
/// The year in which most are made.
const HEIGHT: i32 = 1860;

/// What a player is told of these offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CityNews {
    /// A city, by its place among [`Session::places`], offers so much.
    Offers { city: usize, sum: i64 },
    /// A company, `None` for the player's, got it.
    Paid {
        city: usize,
        sum: i64,
        company: Option<u32>,
    },
    /// The player's company has a station there, but it is joined to no other city.
    NotYet { city: usize, sum: i64 },
}

#[derive(Debug, Clone)]
pub(super) struct Offers {
    draws: SplitMix64,
    /// How wide the map is, in terrain cells.
    width: i32,
    start: Start,
    /// What each city offers now, by its place.
    open: BTreeMap<usize, i64>,
    /// Those that have paid, and offer nothing again.
    paid: BTreeSet<usize>,
    /// Those whose offer the player was told how to get.
    told: BTreeSet<usize>,
    /// How often the others' railways had changed when the cities last looked.
    seen: usize,
}

/// The offers a game begins with: those of a save.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Start {
    /// By the place among [`Session::places`].
    pub open: Vec<(usize, i64)>,
    pub paid: Vec<usize>,
}

/// The chance of an offer in a month, in 10,000 (`0x00422140`): whole numbers all the way, as
/// the original reckons. The map's width is `+0x2155` of it.
fn chance(year: i32, width: i32) -> i32 {
    (50 - (year - HEIGHT).abs()) * (95_000 / width.max(1)) / 70
}

/// How many steps a city of a size offers, at the least and at the most (`0x00422283`).
fn steps(size: f64) -> (i32, i32) {
    match size {
        size if size > 130.0 => (4, 6),
        size if size > 100.0 => (3, 5),
        size if size > 80.0 => (2, 4),
        _ => (1, 3),
    }
}

impl Session {
    /// Lets cities offer a bonus to who connects them, a boot input: in a game whose towns
    /// have sizes, after its places and before any order, or `None`.
    pub fn with_city_bonus(mut self, start: Start) -> Option<Session> {
        if !self.orders.is_empty() || self.tick != 0 || !self.towns_change() {
            return None;
        }
        self.offers = Some(Box::new(Offers {
            draws: SplitMix64::new(self.rules.seed ^ STREAM),
            width: self.world.terrain.cols as i32 - 1,
            open: start.open.iter().copied().collect(),
            paid: start.paid.iter().copied().collect(),
            told: BTreeSet::new(),
            start,
            seen: 0,
        }));
        self.boot_digest.take();
        Some(self)
    }

    /// Whether cities offer such a bonus in this game.
    pub fn has_city_bonus(&self) -> bool {
        self.offers.is_some()
    }

    /// What the cities offer now, by their places among [`Session::places`].
    pub fn city_offers(&self) -> impl Iterator<Item = (usize, i64)> + '_ {
        let offers = self.offers.iter();
        offers.flat_map(|offers| offers.open.iter().map(|(city, sum)| (*city, *sum)))
    }

    pub(super) fn restart_offers(&mut self) {
        let Some(offers) = &self.offers else {
            return;
        };
        let start = offers.start.clone();
        let fresh = Offers {
            draws: SplitMix64::new(self.rules.seed ^ STREAM),
            width: offers.width,
            open: start.open.iter().copied().collect(),
            paid: start.paid.iter().copied().collect(),
            told: BTreeSet::new(),
            start,
            seen: 0,
        };
        self.offers = Some(Box::new(fresh));
    }

    /// As a month ends a city may make an offer (`0x00422100`): not in the first half of the
    /// first year, and not as February, March, August or December ends (`0x0040a6d0`).
    pub(super) fn offer_a_bonus(&mut self, date: ScenarioDate) {
        let Some(mut offers) = self.offers.take() else {
            return;
        };
        let begins = self.start.map_or(0, |start| start.year);
        let carriage = self.carriage.as_ref();
        let slow = carriage.is_some_and(|all| all.freight(self.tick).has_slow_date());
        let too_early = date.year < begins || date.year == begins && date.month <= 6;
        if !slow && !too_early && !matches!(date.month, 2 | 3 | 8 | 12) {
            let likely = chance(date.year as i32, offers.width);
            if offers.draws.between(0, 10_000) < likely {
                let made = self.new_offer(&mut offers);
                if let Some((city, sum)) = made {
                    offers.open.insert(city, sum);
                    self.offers = Some(offers);
                    self.tell(Voice::City(CityNews::Offers { city, sum }));
                    return;
                }
            }
        }
        self.offers = Some(offers);
    }

    /// The city that offers something next, any with the same chance, and how much.
    fn new_offer(&self, offers: &mut Offers) -> Option<(usize, i64)> {
        let joined = self.cities_joined_by_anybody();
        let sizes = self.city_sizes();
        let free: Vec<(usize, f64)> = sizes
            .into_iter()
            .filter(|(city, _)| !offers.open.contains_key(city) && !offers.paid.contains(city))
            .filter(|(city, _)| !joined.iter().any(|(one, _)| one == city))
            .collect();
        if free.is_empty() {
            return None;
        }
        let drawn = offers.draws.between(1, free.len() as i32);
        let (city, size) = free[drawn as usize - 1];
        let (least, most) = steps(size);
        let steps = offers.draws.between(least, most);
        Some((city, i64::from(steps) * STEP))
    }

    /// The sizes of the towns on the map, by their places among [`Session::places`].
    fn city_sizes(&self) -> Vec<(usize, f64)> {
        let Some(carriage) = &self.carriage else {
            return Vec::new();
        };
        let freight = carriage.freight(self.tick);
        let towns: BTreeMap<&str, f64> = freight.towns().collect();
        let places = self.places.iter().enumerate();
        let sized = places.filter_map(|(city, place)| Some((city, *towns.get(&*place.name)?)));
        sized.collect()
    }

    /// The cities that a station of anybody's joins to some other one (`0x00420030`), and whose
    /// station covers each: the first there is (`0x00420280`). `None` is the player's company.
    fn cities_joined_by_anybody(&self) -> Vec<(usize, Option<u32>)> {
        let all = self.all_stations();
        let joined = |city: &String| {
            let mut near = all.iter().filter(|(_, one, _)| one.serves.contains(city));
            near.any(|(_, _, part)| {
                all.iter().any(|(_, far, other)| {
                    part == other && !far.serves.is_empty() && !far.serves.contains(city)
                })
            })
        };
        let owner = |city: &String| {
            let first = all.iter().find(|(_, one, _)| one.serves.contains(city));
            first.map(|(owner, _, _)| *owner)
        };
        let places = self.places.iter().enumerate();
        places
            .filter(|(_, place)| joined(&place.name))
            .filter_map(|(city, place)| Some((city, owner(&place.name)?)))
            .collect()
    }

    /// The cities that offer something look whether they are connected, after somebody's track
    /// or station came to stay (`0x004358d0`). `placed` says that the player's did.
    pub(super) fn pay_city_bonus(&mut self, placed: bool) {
        let changes = self.changes_by_others();
        let Some(offers) = &mut self.offers else {
            return;
        };
        let theirs = std::mem::replace(&mut offers.seen, changes) != changes;
        if !(placed || theirs) || offers.open.is_empty() {
            return;
        }
        let open: Vec<(usize, i64)> = offers.open.iter().map(|(c, s)| (*c, *s)).collect();
        let joined = self.cities_joined_by_anybody();
        let mut news = Vec::new();
        for (city, sum) in open {
            let paid = joined.iter().find(|(one, _)| *one == city);
            let Some((_, company)) = paid.copied() else {
                let name = &self.places[city].name;
                let near = self.stations.iter().any(|one| one.serves.contains(name));
                if near {
                    news.push(CityNews::NotYet { city, sum });
                }
                continue;
            };
            match company {
                None => self.credit_misc(sum as f64),
                Some(company) => self.pay_owner(company, sum as f64),
            }
            news.push(CityNews::Paid { city, sum, company });
        }
        for one in news {
            let Some(offers) = &mut self.offers else {
                return;
            };
            let new = match one {
                CityNews::Paid { city, .. } => {
                    offers.open.remove(&city);
                    offers.paid.insert(city)
                }
                CityNews::NotYet { city, .. } => offers.told.insert(city),
                CityNews::Offers { .. } => true,
            };
            if new {
                self.tell(Voice::City(one));
            }
        }
    }

    /// A company got money that is under no other line of its books.
    pub(super) fn credit_misc(&mut self, sum: f64) {
        self.player.cash += sum;
        self.player.revenue += sum;
        self.note_line(Line::MiscRevenue, sum);
    }

    /// The offers in the digest's text.
    pub(super) fn write_offers(&self, out: &mut String) {
        let Some(offers) = &self.offers else {
            return;
        };
        write!(out, "city-bonus {:x}", offers.draws.state).unwrap();
        for (city, sum) in &offers.open {
            write!(out, " {city}:{sum}").unwrap();
        }
        write!(out, " paid").unwrap();
        for city in &offers.paid {
            write!(out, " {city}").unwrap();
        }
        out.push('\n');
    }

    /// The offers a save began with, for the digest of a game's start.
    pub(super) fn write_offers_at_the_start(&self, out: &mut String) {
        if let Some(offers) = &self.offers {
            writeln!(out, "city-bonus {CITY_BONUS_VERSION} {:?}", offers.start).unwrap();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chance_is_highest_in_1860_and_none_fifty_years_from_it() {
        // 50 * (95000 / 256 = 371) / 70, all whole.
        assert_eq!(chance(1860, 256), 265);
        assert_eq!(chance(1850, 256), chance(1870, 256));
        assert_eq!(chance(1870, 256), 212);
        assert_eq!(chance(1860, 576), 117);
        assert!(chance(1910, 256) <= 0 && chance(1810, 256) <= 0 && chance(1950, 256) < 0);
    }

    #[test]
    fn a_larger_city_offers_more() {
        let all = [18.0, 80.0, 80.5, 100.5, 131.0].map(steps);
        assert_eq!(all, [(1, 3), (1, 3), (2, 4), (3, 5), (4, 6)]);
    }
}
