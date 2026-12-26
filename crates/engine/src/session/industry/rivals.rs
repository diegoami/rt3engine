//! A rival's opportunity to buy an industry, and the valuation it uses.

use std::collections::BTreeSet;

use super::{price, IndustryOwner, Session};
use crate::freight::{Books, CELL_UNITS};
use crate::session::ScenarioDate;

const MIN_CASH: f64 = 300_000.0;
const MIN_PROFIT: f64 = 5_000.0;
const MIN_AGE: i32 = 3;
const MIN_YIELD: f64 = 0.09;
const WAIT_MONTHS: u64 = 6;
const STATION_CELL: f64 = 4.0 * CELL_UNITS;

// The seventh value of each chairman at 0x005f2d43, every 39 bytes.
const READINESS: [i16; 41] = [
    100, 175, 175, 80, 100, 135, 145, 35, 40, 160, 20, 100, 110, 150, 185, 140, 75, 100, 100, 170,
    200, 100, 155, 100, 140, 50, 20, 200, 190, 100, 100, 160, 100, 165, 145, 135, 100, 100, 100,
    170, 175,
];

fn may_look(
    date: ScenarioDate,
    last: Option<ScenarioDate>,
    joined: usize,
    barred: bool,
    monthly: bool,
) -> bool {
    if barred || joined == 0 {
        return false;
    }
    if monthly {
        return last != Some(date);
    }
    let month = |date: ScenarioDate| u64::from(date.year) * 12 + u64::from(date.month);
    matches!(date.month, 11 | 12) && last.is_none_or(|last| month(date) > month(last) + WAIT_MONTHS)
}

fn may_buy(joined: usize, cash: f64, building_barred: bool) -> bool {
    !building_barred && joined >= 2 && cash >= MIN_CASH
}

fn minimum_yield(character: Option<u8>, dearest_bond: Option<f64>) -> f64 {
    let readiness = character.and_then(|id| READINESS.get(usize::from(id)));
    let chairman = readiness.map_or(MIN_YIELD, |&ready| {
        MIN_YIELD * (400.0 - f64::from(ready)) / 300.0
    });
    chairman.max(dearest_bond.unwrap_or_default() + 0.01)
}

fn score(books: &Books, year: i32, price: i64, cash: f64, near: bool) -> Option<f64> {
    let age = year - books.built;
    if age < MIN_AGE || price < 0 || price as f64 > cash {
        return None;
    }
    let (earned, weights) =
        (0..(age as usize).min(5)).fold((0.0, 0.0), |(earned, weights), ago| {
            let weight = 5.0 - ago as f64;
            (earned + books.profit(ago) * weight, weights + weight)
        });
    let earned = earned / weights;
    (earned >= MIN_PROFIT).then_some(earned / price as f64 * if near { 1.1 } else { 0.85 })
}

fn best_purchase(
    offered: impl Iterator<Item = ((usize, i64), f64)>,
    mut best: f64,
) -> Option<(usize, i64)> {
    let mut chosen = None;
    for (purchase, value) in offered {
        if value > best {
            best = value;
            chosen = Some(purchase);
        }
    }
    chosen
}

impl Session {
    /// Marks a look even when the company lacks cash or there is nothing worth buying.
    pub(in crate::session) fn guest_industry_turn(&mut self, date: ScenarioDate) {
        let monthly = self.community() >= Some(5);
        let (Some(industry), Some(guest)) = (&self.industry, &mut self.guest) else {
            return;
        };
        let joined = guest.ways.joined().count();
        if !may_look(
            date,
            guest.industry_look,
            joined,
            industry.rules.bars_buying,
            monthly,
        ) {
            return;
        }
        guest.industry_look = Some(date);
        if !may_buy(joined, self.player.cash, industry.rules.bars_building) {
            return;
        }
        if let Some((works, quote)) = self.guest_industry_choice(date) {
            self.player.cash -= quote as f64;
            self.take_over(works, quote as f64);
        }
    }

    /// Chooses the highest qualifying yield. Equal scores keep the first building.
    fn guest_industry_choice(&self, date: ScenarioDate) -> Option<(usize, i64)> {
        let guest = self.guest.as_deref()?;
        let industry = self.industry.as_deref()?;
        let cash = self.player.cash;
        let dearest = self
            .books()?
            .bonds
            .iter()
            .map(|one| f64::from(one.rate))
            .reduce(f64::max);
        let character = guest.industry_character.filter(|_| guest.whose.player != 0);
        let tile = |point: [f64; 2]| point.map(|axis| (axis / STATION_CELL).floor() as i32);
        let joined: BTreeSet<_> = guest.ways.joined().collect();
        let station_tiles: BTreeSet<_> = self
            .built_stations()
            .iter()
            .filter(|one| joined.contains(&one.id))
            .map(|one| tile(one.at))
            .collect();
        let dear = self.industry_dearness();
        let freight = self.freight()?;
        let offered = freight.standing().filter_map(|(works, placed)| {
            let kind = &freight.map().kinds[placed.kind];
            if !kind.industry || freight.industry_owner(works) != Some(IndustryOwner::Unowned) {
                return None;
            }
            let one = industry.rules.get(&kind.name).filter(|one| one.can_buy)?;
            let books = freight.books(works).expect("a standing building has books");
            let quote = price(&freight, one, books, freight.is_upgraded(works), dear);
            let near =
                station_tiles.contains(&tile([placed.x * CELL_UNITS, placed.z * CELL_UNITS]));
            score(books, date.year as i32, quote, cash, near).map(|value| ((works, quote), value))
        });
        best_purchase(offered, minimum_yield(character, dearest))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: u32, month: u8) -> ScenarioDate {
        ScenarioDate { year, month }
    }

    fn earned(built: i32, amount: f32) -> Books {
        let mut books = Books::new(built);
        books.revenue.fill(amount);
        books
    }

    #[test]
    fn a_look_requires_a_joined_station_and_a_late_month_past_the_wait() {
        let november = date(1830, 11);
        let annual = |now, last, joined, barred| may_look(now, last, joined, barred, false);
        assert!(!annual(date(1830, 10), None, 2, false));
        assert!(!annual(november, None, 0, false));
        assert!(!annual(november, None, 2, true));
        assert!(annual(november, None, 1, false));
        assert!(!annual(november, Some(date(1830, 5)), 2, false));
        assert!(annual(november, Some(date(1830, 4)), 2, false));
        assert!(!annual(date(1830, 12), Some(november), 2, false));
        assert!(annual(date(1830, 12), None, 2, false));
        assert!(annual(date(1831, 11), Some(november), 2, false));
    }

    #[test]
    fn a_monthly_look_keeps_the_station_and_permission_bars() {
        let january = date(1830, 1);
        let june = date(1830, 6);
        let monthly = |now, last, joined, barred| may_look(now, last, joined, barred, true);
        assert!(monthly(january, Some(date(1829, 12)), 1, false));
        assert!(monthly(june, None, 1, false));
        assert!(monthly(june, Some(date(1830, 5)), 1, false));
        assert!(!monthly(june, Some(june), 1, false));
        assert!(!monthly(june, None, 0, false));
        assert!(!monthly(june, None, 2, true));
    }

    #[test]
    fn buying_needs_two_stations_cash_three_years_and_five_thousand_profit() {
        assert!(!may_buy(1, MIN_CASH, false));
        assert!(!may_buy(2, MIN_CASH - 1.0, false));
        assert!(may_buy(2, MIN_CASH, false));
        assert!(!may_buy(2, MIN_CASH, true));

        let eligible = earned(1827, 5_000.0);
        assert!(score(&eligible, 1830, 50_000, 49_999.0, true).is_none());
        assert!(score(&eligible, 1830, 50_000, 50_000.0, true).is_some());
        assert!(score(&earned(1828, 5_000.0), 1830, 50_000, MIN_CASH, true).is_none());
        assert!(score(&earned(1827, 4_999.0), 1830, 50_000, MIN_CASH, true).is_none());

        let mut books = earned(1827, 0.0);
        books.revenue[..3].copy_from_slice(&[8_000.0, 5_000.0, 0.0]);
        let expected = 5_000.0 / 50_000.0 * 1.1;
        assert_eq!(score(&books, 1830, 50_000, MIN_CASH, true), Some(expected));
    }

    #[test]
    fn highest_yield_wins_strictly_over_the_floor_with_the_first_of_ties() {
        let least = minimum_yield(None, None);
        let left = (0, 50_000);
        let right = (1, 50_000);
        assert_eq!(least, 0.09);
        assert_eq!(best_purchase([(left, least)].into_iter(), least), None);
        assert_eq!(
            best_purchase([(left, 0.09001)].into_iter(), least),
            Some(left)
        );
        assert_eq!(
            best_purchase([(left, 0.11), (right, 0.11)].into_iter(), least),
            Some(left)
        );
        assert_eq!(
            best_purchase([(left, 0.11), (right, 0.12)].into_iter(), least),
            Some(right)
        );
        let bond = minimum_yield(None, Some(0.09));
        assert_eq!(best_purchase([(left, 0.095)].into_iter(), bond), None);
        assert!((minimum_yield(Some(20), None) - 0.06).abs() < 1e-12);
        assert!((minimum_yield(Some(10), None) - 0.114).abs() < 1e-12);

        let books = earned(1827, 6_000.0);
        let distant = score(&books, 1830, 50_000, MIN_CASH, false).unwrap();
        let near = score(&books, 1830, 50_000, MIN_CASH, true).unwrap();
        assert_eq!(
            best_purchase([(left, distant), (right, near)].into_iter(), least),
            Some(right)
        );
    }
}
