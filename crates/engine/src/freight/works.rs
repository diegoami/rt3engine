//! A building's monthly run: what it makes and uses up, what it asks for, and
//! whether it upgrades itself (`0x004101e0`).

use super::IndustryOwner;
use super::{Freight, DEMAND_UNIT};

/// Runs of a building in a year.
const RUNS: f64 = 12.0;
/// Factors by the state of the economy, on what is made (`0x005f3368`) and on
/// what is only used up (`0x005f337c`).
const ECONOMY_OUTPUT: [f64; 5] = [0.9, 0.95, 1.0, 1.05, 1.1];
const ECONOMY_USE: [f64; 5] = [0.84, 0.92, 1.0, 1.08, 1.16];
/// Months of demand a new building asks for at once.
const OPENING_MONTHS: f64 = 10.0;
/// Gigawatt-hours a power plant makes of a load (`0x00411428`), and how much more a nuclear
/// one does (`0x004113ce`).
const POWER: f64 = 20.0;
const NUCLEAR: f64 = 6.0;
/// Rates a factory's overhead runs at least at, dollars a load of capacity.
const LEAST_OVERHEAD: f64 = 5_000.0;
/// Both scores of a factory must pass this before it upgrades.
const UPGRADE_SCORE: f32 = 18.0;
const MAX_DEMAND: i32 = 65_000;

/// The four types whose run differs, told by name in the original.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Special {
    None,
    Nuclear,
    Electric,
    /// Makes half the loads it takes in, whatever they are worth.
    Recycling,
}

/// One way a building makes or uses up cargo, by cargo index and loads.
#[derive(Debug, Clone, PartialEq)]
pub struct Recipe {
    /// `None` for a recipe that only uses up, whose loads are a year's.
    pub output: Option<(usize, f64)>,
    pub inputs: Vec<(usize, f64)>,
    /// First and last year, both included.
    pub years: (i32, i32),
}

/// A type of building.
#[derive(Debug, Clone, PartialEq)]
pub struct BuildingKind {
    pub name: String,
    /// Industries keep accounts and upgrade; houses and shops only use up.
    pub industry: bool,
    pub port: bool,
    pub special: Special,
    /// Loads a year of its recipes with inputs.
    pub capacity: f64,
    /// Dollars, for the overhead.
    pub cost: f64,
    pub upgradeable: bool,
    pub recipes: Vec<Recipe>,
}

impl BuildingKind {
    /// Every cargo it names is one of `cargoes`, and a recipe that only uses
    /// up names one.
    pub(super) fn fits(&self, cargoes: usize) -> bool {
        self.recipes.iter().all(|recipe| {
            recipe
                .output
                .iter()
                .chain(&recipe.inputs)
                .all(|&(cargo, loads)| cargo < cargoes && loads.is_finite() && loads >= 0.0)
                && (recipe.output.is_some() || !recipe.inputs.is_empty())
        })
    }

    /// What the upgrade costs, which doubles what it makes (`0x004123e5`).
    pub fn upgrade_cost(&self) -> f64 {
        ((self.cost * 0.65 / 5_000.0).trunc() * 5_000.0).max(5_000.0)
    }

    /// `0x00411ce0`: an industry none of whose recipes lacks inputs. Mines and
    /// farms are not.
    pub(super) fn is_factory(&self) -> bool {
        self.industry
            && (self.recipes.iter().all(|recipe| recipe.output.is_none())
                || self.recipes.iter().all(|recipe| !recipe.inputs.is_empty()))
    }
}

/// `value`, or `least` when it is smaller, against a division by nothing.
fn over(value: f64, least: f64) -> f64 {
    value.max(least)
}

/// What a price over the base price does to output without inputs.
fn output_rate(ratio: f64) -> f64 {
    if ratio < 1.0 {
        (ratio + 1.0) / 2.0
    } else {
        (ratio - 1.0).min(1.0) * 0.15 + 1.0
    }
}

/// What a price over the base price divides pure use by.
fn thrift(ratio: f64) -> f64 {
    if ratio < 1.0 {
        return (ratio + 1.0) / 2.0;
    }
    let rate = (ratio + 0.3) / 1.3;
    if ratio < 2.0 {
        rate
    } else {
        rate * (ratio - 1.0)
    }
}

/// How hard a factory runs for a margin of `margin` dollars a load made, not
/// below nothing.
///
/// **A slip of the original, kept** (`0x00410fdd`). It divides by 0.65 where a
/// multiplication would join the pieces, so the rate passes 1 at $21,125,
/// reaches 1.89 just below $50,000 and falls back to 1.
fn margin_rate(margin: f64) -> f64 {
    let share = margin / 50_000.0;
    if share < 1.0 {
        share / 0.65 + 0.35
    } else {
        1.0
    }
}

/// The money of one run, for the accounts.
#[derive(Default)]
struct Run {
    made: f64,
    revenue: f64,
    material: f64,
    /// Output and inputs at base prices.
    output_par: f64,
    input_par: f64,
    /// Months the scarcest input lasts, of the recipe best supplied.
    supply: f64,
}

impl Freight {
    /// Whether a recipe runs this year (`0x00412560`).
    pub(super) fn applies(&self, recipe: &Recipe) -> bool {
        let year = self.year();
        recipe.years.0 <= year
            && year <= recipe.years.1
            && recipe
                .output
                .iter()
                .chain(&recipe.inputs)
                .all(|&(cargo, _)| self.is_traded(cargo))
    }

    /// Dollars a load made leaves over its inputs (`0x0040faa0`).
    fn margin(&self, cell: usize, recipe: &Recipe) -> f64 {
        let Some((made, loads)) = recipe.output else {
            return 0.0;
        };
        let cost: f64 = recipe
            .inputs
            .iter()
            .map(|&(cargo, loads)| f64::from(self.price(cell, cargo)) * loads)
            .sum();
        (f64::from(self.price(cell, made)) * loads - cost) / over(loads, 0.001)
    }

    /// The share of the capacity each recipe with inputs gets when several
    /// apply. A recipe short of inputs counts 0.2.
    fn shares(&self, cell: usize, kind: &BuildingKind, rate: f64) -> Vec<f64> {
        struct Entry {
            competes: bool,
            supplied: bool,
            score: f64,
            margin: f64,
        }
        let mut entries: Vec<Entry> = Vec::with_capacity(kind.recipes.len());
        for recipe in &kind.recipes {
            let competes =
                recipe.output.is_some() && !recipe.inputs.is_empty() && self.applies(recipe);
            let mut entry = Entry {
                competes,
                supplied: false,
                score: 0.0,
                margin: 0.0,
            };
            if competes {
                let loads = recipe.output.map_or(0.0, |(_, loads)| loads);
                let runs = kind.capacity / over(loads, 0.001) * rate;
                let mut possible = runs;
                for &(cargo, loads) in &recipe.inputs {
                    let (stock, wanted) = (self.stock(cell, cargo), possible * loads);
                    if stock < wanted {
                        possible *= stock / wanted;
                    }
                }
                entry.supplied = possible >= 1e-5;
                entry.score = (possible / over(runs, 0.001)).max(0.0);
                if entry.supplied {
                    entry.score += over(runs, 0.001) * 0.25;
                }
                entry.margin = self.margin(cell, recipe);
            }
            entries.push(entry);
        }
        let supplied = || entries.iter().filter(|entry| entry.supplied);
        let weight: f64 = supplied().map(|entry| entry.score).sum();
        let worth: f64 = supplied().map(|entry| entry.score * entry.margin).sum();
        let mean = over(worth / over(weight, 0.001), 0.001);
        for entry in entries.iter_mut().filter(|entry| entry.supplied) {
            entry.score *= (entry.margin / mean).clamp(0.5, 2.0);
        }
        let total: f64 = entries.iter().map(|entry| entry.score).sum();
        let total = if total > 0.0 { total } else { 0.1 };
        entries
            .iter()
            .map(|entry| match entry {
                Entry {
                    competes: false, ..
                } => 1.0,
                Entry {
                    supplied: false, ..
                } => 0.2,
                _ => entry.score / total,
            })
            .collect()
    }

    /// One monthly run. The `opening` one of a new building asks for ten
    /// months of its inputs at once and leaves the accounts alone.
    pub(super) fn work(&mut self, index: usize, opening: bool) {
        let works = &self.works[index];
        let (cell, upgraded) = (works.cell, works.upgraded);
        let kind = self.map.kinds[works.kind].clone();
        let rate = f64::from(works.size) * if upgraded { 2.0 } else { 1.0 } / RUNS;
        let competing = kind
            .recipes
            .iter()
            .filter(|r| r.output.is_some() && !r.inputs.is_empty() && self.applies(r))
            .count();
        let shares = if competing > 1 {
            let [_, boost] = self.output_factor(index, kind.is_factory(), 0);
            self.shares(cell, &kind, rate * boost)
        } else {
            Vec::new()
        };
        let mut books = Run::default();
        // Loads burnt by a power plant, added up over its recipes.
        let mut burnt = 0.0;
        let mut produced = 0.0;
        for (number, recipe) in kind.recipes.iter().enumerate() {
            if !self.applies(recipe) {
                continue;
            }
            let boost = recipe.output.map_or(1.0, |(made, _)| {
                self.output_factor(index, kind.is_factory(), made)[0]
            });
            let full = self.full_runs(cell, &kind, recipe, rate * boost);
            let mut runs = full;
            if recipe.output.is_some() && !recipe.inputs.is_empty() {
                runs *= shares.get(number).copied().unwrap_or(1.0);
            }
            for &(cargo, loads) in &recipe.inputs {
                let (stock, wanted) = (self.stock(cell, cargo), runs * loads);
                if stock < wanted {
                    runs *= stock / over(wanted, 0.001);
                }
            }
            if kind.special == Special::Recycling {
                runs = full;
            }
            runs = runs.max(0.0);
            let (mut material, mut taken) = (0.0, 0.0);
            let mut lasts = f64::INFINITY;
            for &(cargo, loads) in &recipe.inputs {
                if runs * loads > 0.0 {
                    let stock = self.stock_mut(cell, cargo);
                    let take = (runs * loads).min(f64::from(*stock)) as f32;
                    *stock -= take;
                    let take = f64::from(take);
                    self.flow[cargo].used += take;
                    taken += take;
                    material += take * f64::from(self.price(cell, cargo));
                    books.input_par += take * f64::from(self.map.cargo[cargo].price);
                    lasts = lasts.min((self.stock(cell, cargo) / over(take, 0.001)).min(100.0));
                }
                // The demand is for the full runs, before the shares and the
                // stock cut them.
                let months = if opening { OPENING_MONTHS } else { 1.0 };
                self.want(cell, cargo, months * loads * full);
            }
            burnt += taken;
            if recipe.output.is_none() {
                let pay = match kind.special {
                    Special::Nuclear => 420_000.0,
                    Special::Electric => 70_000.0,
                    _ => 0.0,
                };
                if burnt > 0.0 && runs > 0.0 && pay > 0.0 && !opening && !self.warming_up() {
                    // The loads of the recipes before count again, as in the money.
                    let more = if kind.special == Special::Nuclear {
                        NUCLEAR
                    } else {
                        1.0
                    };
                    let whose = match self.works[index].owner {
                        IndustryOwner::Player => Some(0),
                        IndustryOwner::Rival(company) => Some(company),
                        IndustryOwner::Unowned => None,
                    };
                    *self.power.entry(whose).or_default() += (burnt * more * POWER) as f32;
                }
                if pay > 0.0 && runs > 0.0 {
                    let earned = (material * 1.6 + burnt * pay) / 2.0;
                    books.output_par += earned;
                    books.revenue += earned;
                    books.material += material;
                }
            }
            if let Some((made, loads)) = recipe.output {
                let recycling = kind.special == Special::Recycling;
                let out = if recycling { taken * 0.5 } else { runs * loads };
                if out > 0.0 {
                    let stock = self.stock_mut(cell, made);
                    let before = f64::from(*stock);
                    *stock = (before + out) as f32;
                    let more = f64::from(*stock) - before;
                    self.flow[made].made += more;
                    produced += more;
                    let mut worth = out * f64::from(self.price(cell, made));
                    if recycling {
                        worth = worth * 0.37 + material;
                    }
                    books.made += out;
                    books.output_par += out * f64::from(self.map.cargo[made].price);
                    books.revenue += worth;
                    books.material += material;
                }
            }
            if lasts.is_finite() {
                books.supply = books.supply.max(lasts);
            }
        }
        if self.town_loads.is_some() {
            self.works[index].year_loads += burnt + produced;
        }
        if !opening && self.keeps_accounts(self.works[index].kind) {
            self.review(index, &kind, rate, &books);
        }
    }

    /// The runs a month would have with stock enough.
    fn full_runs(&self, cell: usize, kind: &BuildingKind, recipe: &Recipe, rate: f64) -> f64 {
        let economy = self.economy;
        let ratio = |cargo: usize| {
            f64::from(self.price(cell, cargo)) / over(f64::from(self.map.cargo[cargo].price), 0.001)
        };
        match (recipe.output, recipe.inputs.first()) {
            (None, None) => 0.0,
            // Only the first input's price counts.
            (None, Some(&(cargo, _))) => {
                let thrift = thrift(ratio(cargo));
                let thrift = match kind.special {
                    Special::Nuclear => (thrift + 3.5) / 4.5,
                    Special::Electric => (thrift + 1.2) / 2.2,
                    _ => thrift,
                };
                rate / thrift * ECONOMY_USE[economy]
            }
            (Some((made, _)), None) => rate * output_rate(ratio(made)) * ECONOMY_OUTPUT[economy],
            (Some((_, loads)), Some(_)) => {
                let runs = kind.capacity / over(loads, 0.001) * rate;
                let margin = self.margin(cell, recipe);
                if kind.special == Special::Recycling {
                    runs
                } else if margin < 0.0 {
                    runs * 0.25
                } else {
                    runs * margin_rate(margin) * ECONOMY_OUTPUT[economy]
                }
            }
        }
    }

    /// Adds to a cell's demand (`0x0042b140`).
    fn want(&mut self, cell: usize, cargo: usize, loads: f64) {
        let demand = self.demand(cell, cargo) * DEMAND_UNIT + 0.5 + loads * DEMAND_UNIT;
        self.set_demand(cell, cargo, (demand as i32).min(MAX_DEMAND) as u16);
    }

    /// Works out an industry's profit, writes it down and pays it to the company
    /// that owns it. One nobody owns upgrades itself when it has done well for
    /// long enough.
    fn review(&mut self, index: usize, kind: &BuildingKind, rate: f64, books: &Run) {
        let works = &mut self.works[index];
        let fixed = fixed_overhead(kind, works.upgraded);
        let overhead = variable_overhead(kind, rate, books) + fixed;
        works.books.revenue[0] += books.revenue as f32;
        works.books.material[0] += books.material as f32;
        works.books.overhead[0] += overhead as f32;
        let costs = books.material + overhead;
        match works.owner {
            IndustryOwner::Player => {
                self.profits += books.revenue - costs;
                return;
            }
            IndustryOwner::Rival(company) => {
                *self.rival_profits.entry(company).or_default() += books.revenue - costs;
                return;
            }
            IndustryOwner::Unowned => {}
        }
        if works.upgraded || !kind.upgradeable {
            return;
        }
        let profit = (books.revenue - costs) / over(costs, 1.0);
        let profit_step = match profit {
            p if p >= 1.0 => 2.0,
            p if p >= 0.33 => 1.0,
            p if p >= 0.0 => 0.0,
            p if p >= -0.33 => -3.0,
            _ => -6.0,
        };
        let supply_step = match books.supply {
            s if s >= 12.0 => 1.5,
            s if s >= 5.0 => 1.0,
            s if s >= 2.0 => 0.0,
            s if s >= 0.5 => -3.0,
            _ => -6.0,
        };
        let works = &mut self.works[index];
        works.profit_score = (works.profit_score + profit_step).clamp(-6.0, 36.0);
        works.supply_score = (works.supply_score + supply_step).clamp(-6.0, 36.0);
        let scores = (works.profit_score, works.supply_score);
        if scores.0 > UPGRADE_SCORE && scores.1 >= UPGRADE_SCORE && books.supply >= 10.0 {
            let over = f64::from(scores.0 - UPGRADE_SCORE + scores.1 - UPGRADE_SCORE);
            let chance = over / 36.0 * (1000.0 / 24.0);
            if f64::from(self.rng.between(0, 1000)) < chance {
                self.works[index].upgraded = true;
                self.survey();
            }
        }
    }
}

/// The part of the overhead that follows the business (`0x0041164a`): about
/// half the value added at a fair price, less of it when prices are high and
/// more when they are low, and at least $5,000 a load of capacity.
fn variable_overhead(kind: &BuildingKind, rate: f64, books: &Run) -> f64 {
    let added = books.revenue - books.material;
    let ratio = if books.revenue == 0.0 {
        1.0
    } else {
        added / over(books.output_par - books.input_par, 1.0)
    };
    let mut part = match kind.special {
        Special::Nuclear => 0.6,
        Special::Electric => 0.55,
        _ => 0.5,
    };
    part += if ratio < 1.0 {
        (1.0 - ratio) * 0.4
    } else {
        -(ratio.min(2.0) - 1.0) * 0.1
    };
    let worked = (1.0 - books.input_par / over(books.output_par, 1.0)).clamp(0.0, 1.0);
    part *= over(worked - 0.3, 0.1) / 0.5;
    // Divided by the loads made and multiplied by them again, so nothing made
    // costs nothing but the least.
    let made = added / over(books.made, 0.0001) * books.made;
    (made * part).max(rate * kind.capacity * LEAST_OVERHEAD)
}

/// 0.25 % of the cost a month, its upgrade's with it, three times that for a
/// power plant.
fn fixed_overhead(kind: &BuildingKind, upgraded: bool) -> f64 {
    let part = match kind.special {
        Special::Nuclear | Special::Electric => 3.0,
        _ => 1.0,
    };
    let upgrade = if upgraded { kind.upgrade_cost() } else { 0.0 };
    (kind.cost + upgrade) * 0.0025 * part
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_margin_keeps_the_originals_overshoot() {
        let near = |margin: f64, rate: f64| (margin_rate(margin) - rate).abs() < 1e-9;
        assert!(near(0.0, 0.35) && near(21_125.0, 1.0) && near(50_000.0, 1.0));
        assert!(margin_rate(49_999.0) > 1.88);
    }

    #[test]
    fn prices_drive_output_up_and_use_down() {
        assert_eq!(output_rate(0.0), 0.5);
        assert_eq!((output_rate(2.0), output_rate(9.0)), (1.15, 1.15));
        assert_eq!((thrift(0.0), thrift(1.0)), (0.5, 1.0));
        assert!((thrift(1.6) - 1.9 / 1.3).abs() < 1e-9);
        assert!((thrift(3.0) - 2.0 * 3.3 / 1.3).abs() < 1e-9);
    }

    /// The figures of the guide's textile mill, 1849: $602K taken, $264K of
    /// material and $155K of labour and overhead leave $183K. The guide does not
    /// show the loads; 3.6 of the 4 a year are assumed, so the bounds are wide.
    #[test]
    fn the_overhead_of_a_years_textiles_is_near_the_guides() {
        let kind = BuildingKind {
            name: "Textile Mill".to_owned(),
            industry: true,
            port: false,
            special: Special::None,
            capacity: 4.0,
            cost: 1_100_000.0,
            upgradeable: true,
            recipes: Vec::new(),
        };
        let books = Run {
            made: 3.6 / 12.0,
            revenue: 602_000.0 / 12.0,
            material: 264_000.0 / 12.0,
            output_par: 3.6 * 95_000.0 / 12.0,
            input_par: 3.6 * 30_000.0 / 12.0,
            supply: 0.0,
        };
        let year =
            12.0 * (variable_overhead(&kind, 1.0 / 12.0, &books) + fixed_overhead(&kind, false));
        assert!((120_000.0..190_000.0).contains(&year), "{year}");
    }
}
