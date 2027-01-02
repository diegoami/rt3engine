//! What a company that no person runs decides about its trains, by the original's rules
//! (`docs/evidence/rivals-v1.md`, #429): how many it wants, which locomotive it buys, and
//! where one goes next. What it does with its money is
//! [`rt3_kit::companies::Finance::rivals_month`], and what a session does with both is in
//! `session/rivals.rs`.
//!
//! The original weighs every month what its stations have that another would pay more for
//! (`0x00407bd0`), and has every train look for the best way on wherever it arrives
//! (`0x00408380`). Passengers and mail do not count in either.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use rt3_kit::rivals as kit;

use crate::builders::FOUNDERS_CASH;
use crate::freight::Offer;
use crate::rng::SplitMix64;

/// The version of these rules a new game is started with. In a game of the first only the
/// companies that a map starts with do business, and nobody lays a line. Before the third
/// nobody deals in the shares of others, and no company buys another.
/// Seats and their starting cash come from the map's setup table.
pub const SEATING_VERSION: u32 = 4;
/// Builders value a town by the loads its buildings handled in the previous year.
pub const TOWN_LOADS_VERSION: u32 = 5;
/// A rival can buy one industry on its annual look.
pub const INDUSTRY_VERSION: u32 = 6;
/// A line is charged by its parts, and its stations are as large as their towns ask for. A
/// founder needs three lines to choose from, and the company searches again.
pub const PARTS_VERSION: u32 = 7;
/// A line is laid straight out of its towns with one bend between them, as the original's
/// falls, and given up where that cannot be.
pub const STRAIGHT_VERSION: u32 = 8;
/// Rivers above sea level are water to a rival's line, by the map's own table.
pub const RIVERS_VERSION: u32 = 9;
/// A rival's sheds and towers stand along its line and serve its trains, which start
/// quicker and use less than a person's.
pub const SERVED_VERSION: u32 = 10;
/// A company looks for the town of a later line as the original does, which ends its search
/// at a town that it tried before.
pub const SEARCH_VERSION: u32 = 11;
/// A chairman whom the map names no character for gets one of those its maker checked.
pub const DRAWN_VERSION: u32 = 12;
pub const RIVALS_VERSION: u32 = DRAWN_VERSION;
/// Their lines go over dry valleys on wood, as the original's do at *Average*. No new game has
/// it yet.
pub const VALLEYS_VERSION: u32 = 13;
/// The latest that a game can have.
pub const LATEST_VERSION: u32 = VALLEYS_VERSION;

/// A stream of its own, so that the characters say nothing of the seed's other draws.
const CHARACTER_STREAM: u64 = 0x6368_6172_6163_7431;

/// Gives each chairman without a character one of `pool`, no two the same, as the game's seed
/// draws them. Where the pool runs out they stay without.
pub fn draw_characters(players: &mut [kit::Rival], mut pool: Vec<u8>, seed: u64) {
    let mut draws = SplitMix64::new(seed ^ CHARACTER_STREAM);
    for player in players.iter_mut().filter(|one| one.character == 0) {
        if pool.is_empty() {
            return;
        }
        let drawn = draws.between(0, pool.len() as i32 - 1);
        player.character = pool.remove(drawn as usize);
    }
}

/// A load has to gain more than this to count, in dollars (`0x005c88e0`).
const LEAST_GAIN: f64 = 2_000.0;
/// Loads a station's best cargoes are weighed for.
const WEIGHED: f64 = 6.0;
/// A train of this age is replaced, or given up where there are too many; between this and
/// the other only where there are far too many or too few (`0x00409950`).
const OLD: f64 = 33.0;
const AGING: f64 = 27.0;
/// How many trains too many or too few that is.
const FAR: f64 = 3.0;
/// So many trains are bought at once for each that number is short of what it wants.
const AT_ONCE: f64 = 16.0;
/// By the original's 41 characters, how much in percent they like to deal in shares
/// (`0x005f2d37` and every 39 bytes after): the more, the longer the company keeps its cash
/// before it buys back its own (`0x004021df`).
const DEALS: [u16; 41] = [
    100, 120, 150, 100, 150, 200, 180, 150, 100, 165, 120, 60, 200, 155, 160, 50, 100, 100, 100,
    105, 200, 100, 100, 100, 185, 100, 100, 100, 100, 100, 120, 100, 100, 100, 35, 50, 100, 100,
    120, 100, 155,
];

/// What times the usual cash a chairman's company has to have to buy back its shares.
pub(crate) fn patience(character: Option<u8>) -> f64 {
    let deals = character.and_then(|one| DEALS.get(usize::from(one)));
    deals.map_or(1.0, |percent| f64::from(percent + 300) / 400.0)
}

/// How much a player of a character likes to deal in shares: 1 for the usual one.
pub(crate) fn deals(character: u8) -> f64 {
    let percent = DEALS.get(usize::from(character)).copied();
    f64::from(percent.unwrap_or(100)) / 100.0
}

/// A number by the year: the one of the last step begun.
fn by_year<T: Copy>(steps: &[(i32, T)], year: i32) -> T {
    let step = steps.iter().rev().find(|(from, _)| year >= *from);
    step.unwrap_or(&steps[0]).1
}

/// Cars a rival gives its trains (`0x00408380`).
pub(crate) fn cars(year: i32) -> usize {
    const CARS: [(i32, usize); 9] = [
        (0, 4),
        (1865, 5),
        (1880, 6),
        (1900, 5),
        (1920, 6),
        (1935, 7),
        (1950, 6),
        (1970, 7),
        (1990, 8),
    ];
    by_year(&CARS, year)
}

/// What a rival does with a train of its own as a month begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fate {
    Keep,
    /// It gets a new locomotive.
    Renew,
    Retire,
}

/// What becomes of a train so many years old, of so many where so many are wanted. `poor`
/// says that what it carries is worth less than $30,000, and `gone` that one was retired
/// this month.
pub(crate) fn fate(
    (age, year): (i32, i32),
    (count, wanted): (usize, f64),
    poor: bool,
    gone: bool,
) -> Fate {
    // Old locomotives aged sooner.
    const AGES: [(i32, f64); 6] = [
        (0, 1.3),
        (1850, 1.2),
        (1875, 1.1),
        (1900, 1.0),
        (1925, 0.9),
        (1950, 0.8),
    ];
    let (age, count) = (f64::from(age) * by_year(&AGES, year), count as f64);
    if age >= OLD {
        return match count > wanted {
            false => Fate::Renew,
            true if poor => Fate::Retire,
            true => Fate::Keep,
        };
    }
    if age < AGING {
        return Fate::Keep;
    }
    if count > wanted + FAR && !gone {
        Fate::Retire
    } else if count < wanted - FAR {
        Fate::Renew
    } else {
        Fate::Keep
    }
}

/// How many trains a rival buys as a month begins that has so many and wants so many.
/// `draw` is a number from 0 to 99.
pub(crate) fn to_buy(count: usize, wanted: f64, draw: i32) -> usize {
    let mut short = wanted - count as f64;
    let mut buys = 0;
    while short >= AT_ONCE {
        (buys, short) = (buys + 1, short - AT_ONCE);
    }
    if count + buys == 0 {
        (buys, short) = (1, short - 1.0);
    }
    // One more for sure while it has but one, else by how many it lacks.
    if (short > 0.0 && count + buys <= 1) || short * 10.0 > f64::from(draw) {
        buys += 1;
    }
    buys
}

/// What a rival looks at in a locomotive (`0x004078a0`).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Looks {
    pub acceleration: u32,
    pub reliability: u32,
    pub fuel: f64,
    /// Tons more that take a fiftieth of its speed.
    pub fiftieth: f64,
    pub top_speed: f64,
    /// Years since it was new.
    pub known: i32,
    pub price: f64,
}

/// How good it finds it, where the fastest on sale has a speed. `draw` is from 80 to 120.
pub(crate) fn score(one: &Looks, fastest: f64, draw: i32) -> f64 {
    let made = f64::from(one.acceleration + 15)
        * f64::from(one.reliability + 10)
        * (30.0 - one.fuel)
        * (one.fiftieth.max(1.0) + 4.0).sqrt()
        * one.top_speed;
    let score = made / f64::from(one.known.max(0) + 30) * 10_000.0 / (one.price + 200_000.0);
    let slow = one.top_speed * 2.0 <= fastest && one.top_speed <= 39.0;
    score * f64::from(draw) / 100.0 * if slow { 0.5 } else { 1.0 }
}

/// A rival's stations and the ways between them on its own track.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Ways {
    /// The stations' ids.
    pub stations: Vec<usize>,
    /// Pieces of track from each to each, where any leads there.
    pub pieces: Vec<Vec<Option<f64>>>,
    /// Terrain cells between the first two, as the crow flies.
    pub apart: f64,
}

impl Ways {
    /// The stations with a way to another one, by their ids.
    pub fn joined(&self) -> impl Iterator<Item = usize> + '_ {
        let ways = self.stations.iter().zip(&self.pieces).enumerate();
        ways.filter_map(|(index, (id, ways))| {
            let mut others = ways.iter().enumerate();
            let any = others.any(|(to, way)| to != index && way.is_some());
            any.then_some(*id)
        })
    }
}

/// What the stations of a rival have, and what the others would pay for it.
pub(crate) struct Supply<'a> {
    ways: &'a Ways,
    offers: Vec<Vec<Offer>>,
    year: i32,
}

/// What a station is worth to a rival.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Worth {
    /// Loads that some other station pays more for.
    loads: f64,
    /// What the best six loads gain by the piece of the way.
    rate: f64,
}

/// Dollars of so many loads, the best first.
fn best(mut cargoes: Vec<(f64, f64)>, mut room: f64) -> f64 {
    cargoes.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut sum = 0.0;
    for (loads, gain) in cargoes {
        let taken = loads.min(room);
        sum += taken * gain;
        room -= taken;
        if room <= 0.0 {
            break;
        }
    }
    sum
}

impl<'a> Supply<'a> {
    /// `offers` are what each station has, in the order of the ways'.
    pub fn new(ways: &'a Ways, offers: Vec<Vec<Offer>>, year: i32) -> Supply<'a> {
        Supply { ways, offers, year }
    }

    /// What a load of a station's gains at another.
    fn gain(&self, offer: &Offer, to: usize) -> f64 {
        let mut there = self.offers[to].iter();
        let there = there.find(|one| one.cargo == offer.cargo);
        let gain = there.map_or(0.0, |there| f64::from(there.price - offer.price));
        if gain > LEAST_GAIN {
            gain
        } else {
            0.0
        }
    }

    /// The other stations its trains can go to from one, with the pieces of the way.
    fn reached(&self, from: usize) -> impl Iterator<Item = (usize, f64)> + '_ {
        let ways = self.ways.pieces[from].iter().enumerate();
        ways.filter(move |(to, _)| *to != from)
            .filter_map(|(to, pieces)| Some((to, (*pieces)?)))
    }

    fn worth(&self, station: usize) -> Worth {
        let mut loads = 0.0;
        let mut cargoes = Vec::new();
        for offer in self.offers[station].iter().filter(|one| one.loads > 0.0) {
            let rates = self.reached(station);
            let rates = rates.map(|(to, pieces)| self.gain(offer, to) / (pieces + 40.0));
            let rate = rates.fold(0.0, f64::max);
            if rate > 0.0 {
                loads += f64::from(offer.loads);
                cargoes.push((f64::from(offer.loads), rate));
            }
        }
        Worth {
            loads,
            rate: best(cargoes, WEIGHED),
        }
    }

    /// Whether some train could run.
    fn is_joined(&self, station: usize) -> bool {
        self.reached(station).next().is_some()
    }

    /// How many trains the company wants (`0x00408f70`): for seven tenths of what its
    /// stations have, more in early years and for many stations, and two at least.
    pub fn trains_wanted(&self) -> f64 {
        const EARLY: [(i32, f64); 8] = [
            (0, 1.4),
            (1850, 1.3),
            (1870, 1.15),
            (1890, 1.1),
            (1910, 1.02),
            (1930, 0.98),
            (1950, 0.85),
            (1970, 0.78),
        ];
        /// How fast trains were, by which a long line takes more of them.
        const LONG: [(i32, f64); 3] = [(0, 0.85), (1875, 1.15), (1950, 1.55)];
        const CELLS: f64 = 46.0;
        let joined: Vec<usize> = (0..self.offers.len())
            .filter(|station| self.is_joined(*station))
            .collect();
        if joined.is_empty() {
            return 0.0;
        }
        let loads: f64 = joined.iter().map(|one| self.worth(*one).loads).sum();
        let all = loads / cars(self.year) as f64;
        let mut wanted = all * 0.7 * by_year(&EARLY, self.year);
        if joined.len() == 2 && self.ways.apart > CELLS {
            let more = by_year(&LONG, self.year);
            wanted *= (self.ways.apart / CELLS + more) / (more + 1.0);
        }
        wanted *= match joined.len() {
            ..5 => 0.9,
            5..9 => 1.0,
            9..13 => 1.1,
            13..21 => 1.2,
            _ => 1.3,
        };
        wanted.min(all).max(all * 0.5).max(2.0)
    }

    /// Where a new train begins (`0x00408280`): at the station whose goods gain most, one
    /// that no train of the company has come to first.
    pub fn first(
        &self,
        visited: &BTreeSet<usize>,
        bound: &BTreeMap<usize, usize>,
    ) -> Option<usize> {
        let mut found: Option<(usize, f64)> = None;
        for (index, id) in self.ways.stations.iter().enumerate() {
            if !self.is_joined(index) {
                continue;
            }
            let new = !visited.contains(id) && !bound.contains_key(id);
            let rate = self.worth(index).rate + if new { 1_000.0 } else { 0.0 };
            if found.is_none_or(|(_, best)| rate > best) {
                found = Some((index, rate));
            }
        }
        Some(self.ways.stations[found?.0])
    }

    /// Where a train goes from a station (`0x00408380`): by what it can take there and what
    /// it finds there for the way on, against the time it takes. A place that trains are
    /// bound for already counts for less, one no train has come to for much more.
    pub fn next(
        &self,
        from: usize,
        visited: &BTreeSet<usize>,
        bound: &BTreeMap<usize, usize>,
    ) -> Option<usize> {
        let from = self.ways.stations.iter().position(|id| *id == from)?;
        let room = cars(self.year) as f64;
        let mut found: Option<(usize, f64)> = None;
        for (to, pieces) in self.reached(from) {
            let id = self.ways.stations[to];
            let offers = self.offers[from].iter().filter(|one| one.loads > 0.0);
            let gains = offers.map(|one| (f64::from(one.loads), self.gain(one, to)));
            let taken = best(gains.collect(), room);
            let there = self.worth(to);
            let mut onward = (230.0 / (pieces + 100.0)).min(1.3) * there.rate * 0.5;
            match bound.get(&id) {
                None if !visited.contains(&id) => onward = onward * 8.0 + 400.0,
                None => {}
                Some(trains) => {
                    onward *= match there.loads / *trains as f64 {
                        each if each < 0.4 => 0.0,
                        each if each < 0.8 => 0.3,
                        each if each < 1.2 => 0.5,
                        each if each < 1.8 => 0.7,
                        each if each < 2.5 => 0.85,
                        _ => 1.0,
                    }
                }
            }
            let score = (onward + taken) / (pieces + 40.0);
            if found.is_none_or(|(_, best)| score > best) {
                found = Some((id, score));
            }
        }
        found.map(|(id, _)| id)
    }
}

/// The others on a map as a game begins: a boot input of a session.
#[derive(Debug, Clone, PartialEq)]
pub struct Rivals {
    pub(crate) map: kit::Rivals,
    pub(crate) version: u32,
}

impl Rivals {
    /// `None` where the map has no other company, and nobody who could found one.
    pub fn new(map: kit::Rivals) -> Option<Rivals> {
        Rivals::of_version(map, RIVALS_VERSION)
    }

    /// The same by the rules of a version. By those of the first a player without a company
    /// is nobody.
    pub fn of_version(map: kit::Rivals, version: u32) -> Option<Rivals> {
        let nobody = map.companies.is_empty()
            && (version < 2 || map.players.is_empty())
            && (version < 3 || map.gone.is_empty());
        (!nobody).then_some(Rivals { map, version })
    }

    /// Of a map without others, for a company that the player leaves to go on.
    pub(crate) fn nobody(player_company: u32) -> Rivals {
        Rivals {
            map: kit::Rivals {
                player_company,
                ..kit::Rivals::default()
            },
            version: RIVALS_VERSION,
        }
    }

    /// Whether they found companies and lay lines.
    pub(crate) fn build(&self) -> bool {
        self.version >= 2
    }

    /// Whether everybody deals in everybody's shares, and companies can be bought.
    pub(crate) fn deal(&self) -> bool {
        self.version >= 3
    }

    pub(crate) fn seat_players(&self) -> bool {
        self.version >= SEATING_VERSION
    }

    pub(crate) fn buys_industry(&self) -> bool {
        self.version >= INDUSTRY_VERSION
    }

    pub(crate) fn searches_in_order(&self) -> bool {
        self.version >= SEARCH_VERSION
    }

    /// Whether a company tries as many towns and pairs of them as the original does.
    pub(crate) fn tries_all(&self) -> bool {
        self.version >= PARTS_VERSION
    }

    /// Whether a founder whose pairs of towns run out before three lines or twenty tries has
    /// none, whatever was found (`0x00405208`).
    pub(crate) fn wants_three_lines(&self) -> bool {
        self.version >= PARTS_VERSION
    }

    /// Whether a chairman asks for a line, and the company searches again to lay it.
    pub(crate) fn searches_twice(&self) -> bool {
        self.version >= PARTS_VERSION
    }

    pub(crate) fn lays_straight(&self) -> bool {
        self.version >= STRAIGHT_VERSION
    }

    pub(crate) fn cross_valleys(&self) -> bool {
        self.version >= VALLEYS_VERSION
    }

    pub(crate) fn are_served(&self) -> bool {
        self.version >= SERVED_VERSION
    }

    pub(crate) fn pays_by_parts(&self) -> bool {
        self.version >= PARTS_VERSION
    }

    /// Whether a player without a company would found one in the original and does not here.
    /// What is compared with all companies or players is not known then.
    pub(crate) fn others_would_found(&self) -> bool {
        let runs = |id: u32| {
            self.map
                .companies
                .iter()
                .any(|one| one.chairman == Some(id))
        };
        let mut players = self.map.players.iter();
        !self.build()
            && !self.map.bars.founding
            && players.any(|one| !runs(one.id) && one.cash > FOUNDERS_CASH)
    }

    /// Everything as text, for the digest.
    pub(crate) fn canonical(&self) -> String {
        let rivals = &self.map;
        let mut out = format!("{} {:?}\n", rivals.player_company, rivals.bars);
        // What stands of companies that are no more counts since it can be bought.
        let gone = rivals.gone.iter().filter(|_| self.deal());
        for one in rivals.companies.iter().chain(gone) {
            let books = &one.books;
            writeln!(
                out,
                "company {} {:?} {:?} {} {} {:08x} {:08x} {} {} {} {:?} {:?}",
                one.id,
                one.name,
                one.chairman,
                books.founded_year,
                books.shares,
                books.first_share_price.to_bits(),
                books.dividend_rate.to_bits(),
                books.chairman_salary,
                books.yearly_overhead,
                books.bankruptcy_year,
                books.issued,
                books.bonds
            )
            .unwrap();
            out.push_str(&books.canonical_ledger());
        }
        for one in &rivals.players {
            writeln!(out, "player {one:?}").unwrap();
        }
        if !rivals.yours.is_empty() {
            writeln!(out, "yours {:?}", rivals.yours).unwrap();
        }
        if self.build() {
            writeln!(out, "{:?}", rivals.building).unwrap();
        }
        if self.seat_players() {
            writeln!(
                out,
                "ignore territories at startup {}",
                rivals.ignore_territories_at_start
            )
            .unwrap();
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chairmen_without_a_character_draw_different_ones() {
        let player = |id, character| kit::Rival {
            id,
            name: String::new(),
            cash: 0,
            held: Vec::new(),
            character,
        };
        let drawn = |pool: &[u8], seed| {
            let mut players = vec![player(2, 0), player(3, 9), player(4, 0), player(5, 0)];
            draw_characters(&mut players, pool.to_vec(), seed);
            players.iter().map(|one| one.character).collect::<Vec<u8>>()
        };
        let pool = [4, 5, 17, 20, 25];
        let mut seen = BTreeSet::new();
        for seed in 0..200 {
            let all = drawn(&pool, seed);
            assert_eq!(all, drawn(&pool, seed));
            assert_eq!(all[1], 9, "one with a character keeps it");
            let new = [all[0], all[2], all[3]];
            assert!(new.iter().all(|one| pool.contains(one)));
            assert_eq!(BTreeSet::from(new).len(), 3);
            seen.insert(new);
        }
        assert!(seen.len() > 50, "of 60 there are: {}", seen.len());
        // Where there are too few, the last stay without.
        assert_eq!(drawn(&[7], 1), [7, 9, 0, 0]);
    }

    /// Three stations in a row, 100 and 300 pieces apart; the first has coal that the
    /// others want, the last goods for the first.
    fn ways() -> Ways {
        let row = [0.0, 100.0, 400.0];
        let pieces = row.map(|a: f64| row.map(|b: f64| Some((a - b).abs())).to_vec());
        Ways {
            stations: vec![11, 12, 13],
            pieces: pieces.to_vec(),
            apart: 30.0,
        }
    }

    fn offers(loads: [[f32; 2]; 3], prices: [[i32; 2]; 3]) -> Vec<Vec<Offer>> {
        let at = |(loads, prices): ([f32; 2], [i32; 2])| {
            let each = loads.into_iter().zip(prices).enumerate();
            each.map(|(cargo, (loads, price))| Offer {
                cargo,
                loads,
                price,
            })
            .collect()
        };
        loads.into_iter().zip(prices).map(at).collect()
    }

    #[test]
    fn a_train_goes_where_its_goods_gain_most_for_the_way() {
        let ways = ways();
        let prices = [[1_000, 20_000], [12_000, 1_000], [16_000, 1_000]];
        let supply = Supply::new(
            &ways,
            offers([[8.0, 0.0], [0.0; 2], [0.0, 3.0]], prices),
            1850,
        );
        let (all, none) = (BTreeSet::from([11, 12, 13]), BTreeMap::new());
        // $11,000 a load over 100 pieces beats $15,000 over 400.
        assert_eq!(supply.next(11, &all, &none), Some(12));
        // From the middle there is nothing to take: it goes where most is to be had.
        assert_eq!(supply.next(12, &all, &none), Some(11));
        assert_eq!(supply.first(&all, &none), Some(11));
        // A place no train has come to is looked at first.
        let some = BTreeSet::from([11, 12]);
        assert_eq!(supply.first(&some, &none), Some(13));
        // Where many are bound already there is nothing to find.
        assert_eq!(supply.next(12, &all, &BTreeMap::from([(11, 30)])), Some(13));
        // A gain of $2,000 and less is none.
        let flat = Supply::new(&ways, offers([[8.0, 0.0]; 3], [[1_000, 0]; 3]), 1850);
        assert_eq!(flat.trains_wanted(), 2.0);
        assert_eq!(flat.worth(0), Worth::default());
    }

    #[test]
    fn it_wants_trains_for_most_of_what_its_stations_have() {
        let ways = ways();
        let prices = [[1_000, 20_000], [12_000, 1_000], [16_000, 1_000]];
        let loads = [[80.0, 0.0], [0.0; 2], [0.0, 40.0]];
        let wanted = |year| Supply::new(&ways, offers(loads, prices), year).trains_wanted();
        // 120 loads, four to a train: 30 of them, times 0.7, 1.3 and 0.9.
        assert!((wanted(1855) - 30.0 * 0.7 * 1.3 * 0.9).abs() < 1e-9);
        // 17 in 1975, but no less than half.
        assert!((wanted(1975) - (120.0 / 7.0) * 0.5).abs() < 1e-9);
        let mut apart = ways.clone();
        apart.pieces = vec![vec![None; 3]; 3];
        assert_eq!(
            Supply::new(&apart, offers(loads, prices), 1855).trains_wanted(),
            0.0
        );
    }

    #[test]
    fn trains_are_bought_one_by_one_and_old_ones_replaced() {
        assert_eq!((to_buy(0, 2.0, 99), to_buy(1, 2.0, 99)), (2, 1));
        // Four short: with four chances in ten.
        assert_eq!((to_buy(6, 10.0, 39), to_buy(6, 10.0, 40)), (1, 0));
        assert_eq!((to_buy(10, 6.0, 0), to_buy(3, 40.0, 99)), (0, 2));
        let of = |age, count, poor, gone| fate((age, 1900), (count, 5.0), poor, gone);
        assert_eq!(of(26, 20, true, false), Fate::Keep);
        assert_eq!(
            (of(27, 9, true, false), of(27, 9, true, true)),
            (Fate::Retire, Fate::Keep)
        );
        assert_eq!(of(27, 1, true, false), Fate::Renew);
        assert_eq!(of(33, 5, true, false), Fate::Renew);
        assert_eq!(
            (of(33, 6, true, true), of(33, 6, false, false)),
            (Fate::Retire, Fate::Keep)
        );
        // In 1840 a train of 26 years is as old.
        assert_eq!(fate((26, 1840), (5, 5.0), true, false), Fate::Renew);
    }

    #[test]
    fn a_fast_and_cheap_locomotive_is_liked() {
        let one = Looks {
            acceleration: 3,
            reliability: 4,
            fuel: 7.0,
            fiftieth: 4.0,
            top_speed: 45.0,
            known: 5,
            price: 40_000.0,
        };
        let usual = score(&one, 45.0, 100);
        let dear = Looks {
            price: 90_000.0,
            ..one
        };
        let slow = Looks {
            top_speed: 22.0,
            ..one
        };
        assert!(score(&dear, 45.0, 100) < usual);
        assert!(score(&slow, 45.0, 100) < usual * 22.0 / 45.0 * 0.51);
        assert!((score(&one, 45.0, 120) / usual - 1.2).abs() < 1e-9);
    }

    #[test]
    fn a_chairmans_character_says_how_long_the_cash_is_kept() {
        assert_eq!((patience(None), patience(Some(0))), (1.0, 1.0));
        assert_eq!((patience(Some(5)), patience(Some(34))), (1.25, 0.8375));
        assert_eq!(patience(Some(200)), 1.0);
        assert_eq!([1864, 1865, 1949, 1990].map(cars), [4, 5, 7, 8]);
    }
}
