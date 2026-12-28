//! What an industry earned, by year, and what a buyer pays for it
//! (`docs/evidence/industry-ownership-v1.md`).
//!
//! Every industry keeps its books, whoever owns it: ten years of revenue, of
//! material and of overhead. They are part of a game's state only in a game
//! whose company can own industry ([`Freight::keep_books`]).

use super::IndustryOwner;
use super::{Freight, Recipe, MONTHS_A_YEAR};

/// Years an industry's books go back, this one with them (`0x004101e0`, object
/// `+0x310`, `+0x338`, `+0x360`).
pub const YEARS_KEPT: usize = rt3_kit::buildings::YEARS_KEPT;
/// Years a price looks back on, and the years after which it follows the
/// earnings alone (`0x0040d540`).
const YEARS_PRICED: usize = 5;
/// What a year's profit is of the price it justifies.
const YIELD: f64 = 0.09;
/// The least a price is of what the industry cost.
const LEAST_PART: f64 = 0.7;

/// An industry's money by year, this year first, in dollars.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Books {
    /// The year it was put up.
    pub built: i32,
    pub revenue: [f32; YEARS_KEPT],
    pub material: [f32; YEARS_KEPT],
    pub overhead: [f32; YEARS_KEPT],
}

impl Books {
    pub fn new(built: i32) -> Books {
        Books {
            built,
            ..Books::default()
        }
    }

    /// What was left of a year, `ago` years back.
    pub fn profit(&self, ago: usize) -> f64 {
        f64::from(self.revenue[ago] - self.material[ago] - self.overhead[ago])
    }

    pub(super) fn end_year(&mut self) {
        for line in [&mut self.revenue, &mut self.material, &mut self.overhead] {
            line.rotate_right(1);
            line[0] = 0.0;
        }
    }

    /// What it is sold for in a `month` (from 1) of a `year` (`0x0040d540`):
    /// what the last five years' profits are worth at 9 %, recent ones weighing
    /// more, mixed with its cost while it is younger than five years, and never
    /// under 70 % of the cost. `cost` is the type's base, with the upgrade where
    /// it has one.
    pub fn price(&self, cost: f64, year: i32, month: u32) -> i64 {
        let age = (year - self.built + 1).max(0);
        let (mut worth, mut weights) = (0.0, 0.0);
        for ago in 0..YEARS_PRICED.min(age as usize) {
            let (mut profit, mut weight) = (self.profit(ago), 6.0 - ago as f64);
            if ago == 0 {
                // This year counts by the months of it that are over.
                let part = f64::from(month - 1) / f64::from(MONTHS_A_YEAR);
                if part <= 0.0 {
                    continue;
                }
                profit /= part;
                weight *= part;
            }
            worth += weight * profit;
            weights += weight;
        }
        let earned = worth / f64::max(weights, 1.0) / YIELD;
        let part = (f64::from(age) * 0.2).min(1.0);
        let price = (part * earned + (1.0 - part) * cost).max(cost * LEAST_PART);
        let step = match price {
            p if p < 400_000.0 => 10_000.0,
            p if p < 1_000_000.0 => 50_000.0,
            _ => 100_000.0,
        };
        (((price / step + 0.5) as i64).max(1)) * step as i64
    }
}

impl Freight {
    /// Counts the books of the industries, and who owns them, as part of the
    /// state from now on.
    pub fn keep_books(&mut self) {
        self.keeps_books = true;
    }

    /// Gives the buildings the books that they have in a save, in its order: the year each
    /// was put up, and its revenue, material and overhead by year.
    pub(crate) fn go_on_with_books(&mut self, saved: &[(u16, [[f32; YEARS_KEPT]; 3])]) {
        for (works, (built, lines)) in self.works.iter_mut().zip(saved) {
            let [revenue, material, overhead] = *lines;
            works.books = Books {
                built: i32::from(*built),
                revenue,
                material,
                overhead,
            };
        }
    }

    /// Gives the industries the upgrades that they have in a save, and how far they have come
    /// to one, in the order of its buildings. `None` where one does not read.
    pub(crate) fn go_on_with_upgrades(
        &mut self,
        saved: impl Iterator<Item = Option<(bool, [f32; 2])>>,
    ) -> Option<()> {
        let kinds = &self.map.kinds;
        let buildings = self.works.iter_mut().zip(&self.map.buildings);
        for ((works, placed), saved) in buildings.zip(saved) {
            if kinds[placed.kind].industry {
                (works.upgraded, [works.profit_score, works.supply_score]) = saved?;
            }
        }
        self.survey();
        Some(())
    }

    /// The books of a building, by its place in [`super::FreightMap::buildings`].
    pub fn books(&self, building: usize) -> Option<&Books> {
        Some(&self.works.get(building)?.books)
    }

    /// Whether a building was upgraded, by itself or for money.
    pub fn is_upgraded(&self, building: usize) -> bool {
        self.works.get(building).is_some_and(|works| works.upgraded)
    }

    /// Upgrades a building: from now on it makes twice as much, and costs more to keep.
    pub(crate) fn upgrade(&mut self, building: usize) {
        if let Some(works) = self.works.get_mut(building) {
            works.upgraded = true;
            self.survey();
        }
    }

    /// The recipes of a kind that run this year.
    pub fn recipes_now(&self, kind: usize) -> impl Iterator<Item = &Recipe> {
        let kind = self.map.kinds.get(kind);
        let recipes = kind.into_iter().flat_map(|kind| &kind.recipes);
        recipes.filter(|recipe| self.applies(recipe))
    }

    /// The most a building of a kind makes in a year where prices are the base
    /// ones, for one of size 1 and not upgraded: its capacity where it takes
    /// something in, and what grows or is dug without.
    pub fn output_of(&self, kind: usize) -> f64 {
        let (mut fed, mut own) = (false, 0.0);
        for recipe in self.recipes_now(kind) {
            match recipe.output {
                Some((_, loads)) if recipe.inputs.is_empty() => own += loads,
                Some(_) => fed = true,
                None => {}
            }
        }
        own + self
            .map
            .kinds
            .get(kind)
            .filter(|_| fed)
            .map_or(0.0, |kind| kind.capacity)
    }

    /// Gives a building to the player's company, or takes it away from it.
    pub fn set_owned(&mut self, building: usize, owned: bool) {
        let owner = if owned {
            IndustryOwner::Player
        } else {
            IndustryOwner::Unowned
        };
        self.set_industry_owner(building, owner);
    }

    /// The owner of a numbered building.
    pub fn industry_owner(&self, building: usize) -> Option<IndustryOwner> {
        self.works.get(building).map(|works| works.owner)
    }

    /// Records a change of owner without changing what the building earned.
    pub fn set_industry_owner(&mut self, building: usize, owner: IndustryOwner) {
        if let Some(works) = self.works.get_mut(building) {
            works.owner = owner;
        }
    }

    /// What the company's industries earned since it was last asked for. A loss
    /// counts below zero.
    pub fn take_profits(&mut self) -> f64 {
        std::mem::take(&mut self.profits)
    }

    /// The gigawatt-hours that were made since it was last asked, by who has the plants.
    pub(crate) fn take_power(&mut self) -> std::collections::BTreeMap<Option<u32>, f32> {
        std::mem::take(&mut self.power)
    }

    pub(crate) fn take_rival_profits(&mut self) -> std::collections::BTreeMap<u32, f64> {
        std::mem::take(&mut self.rival_profits)
    }

    pub(crate) fn take_rival_profit(&mut self, company: u32) -> f64 {
        self.rival_profits.remove(&company).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The one industry a company owns in the original's files, a grain farm of
    /// 1873 in *Tutorial 2*. Of its profits its owner's ledger has those of 1877
    /// to 1879 and two months of 1876, so it was bought in November 1876. The
    /// ledger carries it at $500,000.
    #[test]
    fn a_farm_costs_what_its_owner_paid_in_the_originals_file() {
        let mut books = Books::new(1873);
        for (ago, (revenue, overhead)) in [
            (121_187.0 * 10.0 / 12.0, 74_784.0 * 10.0 / 12.0),
            (157_712.0, 94_319.0),
            (162_588.0, 97_049.0),
            (27_459.0, 16_377.0),
        ]
        .into_iter()
        .enumerate()
        {
            books.revenue[ago] = revenue;
            books.overhead[ago] = overhead;
        }
        assert_eq!(books.price(200_000.0, 1876, 11), 500_000);
    }

    #[test]
    fn a_price_follows_age_and_earnings() {
        let mut books = Books::new(1850);
        // Before its first year is over it costs what its type does.
        assert_eq!(books.price(1_100_000.0, 1850, 1), 900_000);
        books.revenue = [90_000.0; YEARS_KEPT];
        // Old enough, only what it earns counts: 90,000 at 9 %.
        assert_eq!(books.price(500_000.0, 1860, 1), 1_000_000);
        // One that loses money keeps 70 % of its cost.
        books.overhead = [200_000.0; YEARS_KEPT];
        assert_eq!(books.price(500_000.0, 1860, 1), 350_000);
        books.end_year();
        assert_eq!((books.profit(0), books.profit(1)), (0.0, -110_000.0));
    }
}
