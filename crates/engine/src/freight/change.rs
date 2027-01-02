//! Towns gain and lose buildings as each month begins (#494,
//! `docs/evidence/town-change-v1.md`).
//!
//! A town compares what it wants of industry, of municipal buildings and of houses with
//! what it has, takes some down and puts some up (`0x004235c0`). It is part of the state
//! only in a game that was begun with it ([`Freight::let_towns_change`]).

use super::IndustryOwner;
use std::sync::Arc;

use super::grow::{Growing, GROWING};
use super::settle::{target, Builder, Class, Settlement, Town};
use super::{Freight, Land, Placed, Works};
use crate::rng::SplitMix64;

/// The step as it is now, for a game's boot record.
/// From 2 on the towns' sizes change by the year (`grow.rs`).
pub const TOWNS_VERSION: u32 = 2;
/// The same step on a map that has a town whose name takes a letter beyond ASCII. It is read
/// as the map has it, so that whoever looks for the town by its name finds it (#780). Only
/// such a map has this version.
pub const TOWNS_NAMED_VERSION: u32 = 3;

const MONTH: f64 = 1.0 / 12.0;
/// The part of what is lacking that a month closes, and of a town that a year replaces.
const CLOSED: f64 = MONTH / 9.0;
const REPLACED: f64 = 0.007;
/// So near to what it wants a town takes its time.
const NEAR: f64 = 2.1;
/// How many looks and, at a shore, places are tried in a month; the opening has more.
const LOOKS: usize = 10;
const SHORE_TRIES: i32 = 350;
/// Years an industry is left in peace, and what the years since weigh, the last first.
const YOUNG: i32 = 3;
const WEIGHTS: [f64; 3] = [4.0, 3.0, 2.0];
/// Sets the step's draws apart from the opening's, which have the seed as it is.
const STREAM: u64 = 0x7e57_ab1e_70e4_5494;

/// What the towns of a map build by: a boot input.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub land: Land,
    /// `year` and `density` are the opening's.
    pub rules: Settlement,
    /// The towns' sizes at the opening, by their place among the towns.
    pub sizes: Vec<f64>,
    /// How much denser the map gets in a year of each decade; the last holds on.
    pub growth: [f32; 5],
    /// The scenario's *Use Slow Date*: no building comes or goes.
    pub slow: bool,
    /// The scenario has no money: no town's size changes.
    pub moneyless: bool,
    /// The buildings that stood on the map before the game, which no town takes down: so
    /// many, the first.
    pub fixed: usize,
    pub seed: u64,
}

/// The step's state.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Change {
    pub(super) plan: Arc<Plan>,
    /// The open cells of each town, by its place.
    cells: Arc<Vec<Vec<usize>>>,
    pub(super) draws: SplitMix64,
    pub(super) density: f32,
    /// The sizes as they are now, in a game where they change.
    pub(super) growing: Option<Growing>,
}

/// What a month did: the buildings that went and those that came, by their places.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Changed {
    pub gone: Vec<usize>,
    pub come: Vec<usize>,
}

/// What the game knows of a building or a place that the model does not.
pub struct Wider<'a> {
    /// Whether a company built it: it is none of the town's.
    pub by_company: &'a dyn Fn(usize) -> bool,
    /// Whether another company owns it: it does not go.
    pub owned: &'a dyn Fn(usize) -> bool,
    /// Whether a building of a kind may stand at a place, in terrain cells: what is not
    /// the model's lies there, as track and stations.
    pub clear: &'a dyn Fn(usize, [f64; 2]) -> bool,
}

impl Freight {
    /// Keeps what the towns build by. It changes nothing yet.
    pub fn plan_towns(&mut self, plan: Plan) {
        self.plan = Some(Arc::new(plan));
    }

    /// Lets the towns change from now on by the rules of a version, as part of the state.
    /// Whether it has a plan for them. An industry's books decide whether it goes, so they are of the state then.
    pub fn let_towns_change(&mut self, version: u32) -> bool {
        let Some(plan) = self.plan.clone() else {
            return false;
        };
        self.keep_books();
        let owners = &plan.rules.owners;
        let cells = plan.rules.towns.iter().map(|town| {
            let own = |cell: &usize| owners.get(*cell) == Some(&town.id);
            let open = |cell: &usize| super::settle::is_open(&plan.land, &self.map.ground, *cell);
            let cells = 0..self.map.ground.cells();
            cells.filter(|cell| own(cell) && open(cell)).collect()
        });
        let mut density = plan.rules.density as f32;
        // The years a game runs alone before it opens are years too.
        for _ in 0..self.warm_up / super::QUARTERS_A_YEAR {
            density *= 1.0 + plan.growth[0];
        }
        self.change = Some(Box::new(Change {
            cells: Arc::new(cells.collect()),
            draws: SplitMix64::new(plan.seed ^ STREAM),
            density,
            growing: (version >= GROWING).then(|| Growing::new(&plan)),
            plan,
        }));
        true
    }

    /// Whether the map's days pass by the hour (*Use Slow Date*).
    pub fn has_slow_date(&self) -> bool {
        self.change.as_ref().is_some_and(|change| change.plan.slow)
    }

    /// The town nearest to a place in the world.
    pub(crate) fn nearest_town(&self, [x, z]: [f64; 2]) -> Option<String> {
        let towns = &self.change.as_ref()?.plan.rules.towns;
        let far = |town: &&super::settle::Town| {
            let [x, z] = [
                x / super::CELL_UNITS - town.x,
                z / super::CELL_UNITS - town.z,
            ];
            x * x + z * z
        };
        let towns = towns.iter().filter(|town| !town.region);
        let nearest = towns.min_by(|a, b| far(a).total_cmp(&far(b)));
        nearest.map(|town| town.name.clone())
    }

    /// The towns, regions left out, by their names, with their sizes now, in a game that has
    /// them.
    pub fn towns(&self) -> impl Iterator<Item = (&str, f64)> {
        let change = self.change.iter();
        change.flat_map(|change| {
            let towns = change.plan.rules.towns.iter().enumerate();
            let towns = towns.filter(|(_, town)| !town.region);
            towns.map(|(place, town)| (town.name.as_str(), change.size(place)))
        })
    }

    /// Whether they do.
    pub fn towns_change(&self) -> bool {
        self.change.is_some()
    }

    /// How dense the map is now; `None` where the towns do not change.
    pub fn density(&self) -> Option<f32> {
        self.change.as_ref().map(|change| change.density)
    }

    /// Whether a building went. Its place in the list stays, as orders name an industry by
    /// it; nothing else counts it.
    pub fn is_gone(&self, building: usize) -> bool {
        self.works.get(building).is_some_and(|works| works.gone)
    }

    /// What a building would be sold for now, whoever may buy it (`0x0040d540`): of a house
    /// and a church what the original's bulldozer asks too.
    pub fn worth(&self, building: usize) -> Option<i64> {
        let works = self.works.get(building).filter(|works| !works.gone)?;
        let cost = self.map.kinds[works.kind].cost;
        Some(works.books.price(cost, self.year(), self.month()))
    }

    /// The buildings that stand, by their places.
    pub fn standing(&self) -> impl Iterator<Item = (usize, &Placed)> {
        let all = self.map.buildings.iter().enumerate();
        all.filter(|(index, _)| !self.is_gone(*index))
    }

    /// Buildings are gone from the map, whosever they were (`0x0042fc90`). What they made
    /// lies where it is.
    pub fn lose_buildings(&mut self, gone: &[usize]) {
        if gone.is_empty() {
            return;
        }
        for building in gone {
            self.leave(*building);
            self.works[*building].owner = IndustryOwner::Unowned;
        }
        self.survey();
        self.survey_express();
    }

    /// A new year has begun, so many after the first (`0x0040a160`, `0x0040a350`), in a game
    /// with money or without.
    pub fn towns_year(&mut self, years: i32, paid: bool) {
        if let Some(mut change) = self.change.take() {
            self.grow_towns(&mut change, paid);
            let decade = usize::try_from(years / 10).unwrap_or(0).min(4);
            change.density *= 1.0 + change.plan.growth[decade];
            self.change = Some(change);
        }
    }

    /// A month begins (`0x00421c20`): every town and region in turn.
    pub fn change_towns(&mut self, wider: &Wider) -> Changed {
        let mut changed = Changed::default();
        let Some(mut change) = self.change.take() else {
            return changed;
        };
        let plan = Arc::clone(&change.plan);
        if !plan.slow {
            for place in 0..plan.rules.towns.len() {
                for class in [Class::Industry, Class::Municipal, Class::House] {
                    self.change_class(&mut change, &plan, place, class, wider, &mut changed);
                }
            }
        }
        self.change = Some(change);
        if changed != Changed::default() {
            self.survey();
            self.survey_express();
            for building in &changed.come {
                self.work(*building, true);
            }
        }
        changed
    }

    /// One class of one town (`0x004235c0`).
    fn change_class(
        &mut self,
        change: &mut Change,
        plan: &Plan,
        place: usize,
        class: Class,
        wider: &Wider,
        changed: &mut Changed,
    ) {
        let (town, size) = (&plan.rules.towns[place], change.size(place));
        let cells = &change.cells[place];
        if cells.is_empty() || (class == Class::Industry && !self.can_build_any(plan, town)) {
            return;
        }
        let density = f64::from(change.density);
        let wanted = target(town, size, cells.len(), class, self.economy, density);
        let mut have = self.has(plan, town, class, wider);
        let near = |have: i64| (wanted - have as f64).abs() <= NEAR;

        let over = match have as f64 > wanted {
            true => 1.0 - wanted / have.max(1) as f64,
            false => 0.0,
        };
        let over = if near(have) { over * 0.2 } else { over };
        let go = have as f64 * (CLOSED * over + MONTH * REPLACED);
        for _ in 0..drawn(&mut change.draws, go, 30_000).min(have) {
            let went = self.weakest(&mut change.draws, plan, town, class, wider);
            if let Some(building) = went {
                // What it made lies in its cell and stays there.
                self.leave(building);
                changed.gone.push(building);
            }
            have -= went.map_or(1, |building| i64::from(self.works[building].size).max(1));
        }

        let mut lack = (CLOSED * (wanted - have as f64)).max(0.0);
        if near(have) {
            lack *= match lack {
                lack if lack > 4.0 => 0.2,
                lack if lack > 2.5 => 0.5,
                _ => 0.65,
            };
        }
        let come = lack + wanted * MONTH * REPLACED;
        let mut left = drawn(&mut change.draws, come, 10_000);
        while left > 0 {
            let clear = |kind: usize, at: [f64; 2]| (wider.clear)(kind, at);
            let mut builder = Builder {
                land: &plan.land,
                ground: &self.map.ground,
                rules: &plan.rules,
                rng: change.draws.clone(),
                placed: self.standing().map(|(_, placed)| placed.clone()).collect(),
                year: self.year(),
                looks: LOOKS,
                shore_tries: SHORE_TRIES,
                clear: Some(&clear),
            };
            let kind = builder.choose(town, size, class);
            let house = class == Class::House;
            let built = kind.map(|kind| builder.place(town, size, kind, house, cells));
            let placed = builder
                .placed
                .pop()
                .filter(|_| built.is_some_and(|size| size > 0));
            change.draws = builder.rng;
            let Some(built) = built else {
                break;
            };
            left -= i64::from(built).max(1);
            if let Some(Ok(building)) = placed.map(|placed| self.raise(&placed)) {
                changed.come.push(building);
            }
        }
    }

    /// Whether a town's list has an industry that can be built now.
    fn can_build_any(&self, plan: &Plan, town: &Town) -> bool {
        let year = self.year();
        town.industries.iter().any(|(kind, _)| {
            let traits = &plan.rules.traits[*kind];
            traits.class == Class::Industry && traits.allowed && traits.first_year <= year
        })
    }

    /// The buildings of a class that stand in a town, by their places.
    pub(super) fn of_town<'a>(
        &'a self,
        plan: &'a Plan,
        town: &'a Town,
        class: Class,
    ) -> impl DoubleEndedIterator<Item = usize> + 'a {
        let all = self.map.buildings.iter().zip(&self.works).enumerate();
        let own = move |placed: &Placed, works: &Works| {
            !works.gone && placed.town == town.id && plan.rules.traits[placed.kind].class == class
        };
        all.filter(move |(_, (placed, works))| own(placed, works))
            .map(|(index, _)| index)
    }

    /// What a town has of a class, counted by size, without what companies built
    /// (`0x00422900`).
    fn has(&self, plan: &Plan, town: &Town, class: Class, wider: &Wider) -> i64 {
        let own = self.of_town(plan, town, class);
        let own = own.filter(|building| !(wider.by_company)(*building));
        own.map(|building| i64::from(self.works[building].size))
            .sum()
    }

    /// The building of a class that goes, if one can (`0x00422be0`): each has a number, and
    /// the highest goes. The original goes from the newest to the oldest, and so does this.
    fn weakest(
        &self,
        draws: &mut SplitMix64,
        plan: &Plan,
        town: &Town,
        class: Class,
        wider: &Wider,
    ) -> Option<usize> {
        let count = self.of_town(plan, town, class).count() as i32;
        let mut worst: Option<(f64, usize)> = None;
        for building in self.of_town(plan, town, class).rev() {
            let works = &self.works[building];
            if building < plan.fixed
                || works.owner != IndustryOwner::Unowned
                || (wider.owned)(building)
            {
                continue;
            }
            let number = match class {
                Class::Industry => self.weakness(draws, works, count),
                _ => f64::from(draws.between(1, 1_000)),
            };
            if worst.is_none_or(|(most, _)| number > most) {
                worst = Some((number, building));
            }
        }
        worst.map(|(_, building)| building)
    }

    fn weakness(&self, draws: &mut SplitMix64, works: &Works, count: i32) -> f64 {
        let age = self.year() - works.books.built + 1;
        let mut number = if age < YOUNG {
            f64::from(draws.between(1, 20))
        } else {
            let (mut earned, mut took) = (0.0, 0.0);
            for (ago, weight) in (1..=age.min(YOUNG) as usize).zip(WEIGHTS) {
                earned += weight * works.books.profit(ago);
                took += weight * f64::from(works.books.revenue[ago]);
            }
            let margin = (earned / f64::max(took, 1.0)).max(-3.0);
            let number = (1.01 - margin) * f64::from(draws.between(300, 1_000));
            match number < 1.0 {
                true => f64::from(draws.between(1, 5)),
                false => number,
            }
        };
        let recipes = &self.map.kinds[works.kind].recipes;
        if recipes.iter().all(|recipe| recipe.output.is_none()) {
            let first = draws.between(0, count.max(1)) == 0;
            let of = draws.between(0, 3);
            number = f64::from(if first { 999_999_990 + of } else { of + 1 });
        }
        number
    }
}

/// A whole number with a mean: its whole part, and one more by the chance of the rest, drawn
/// from 0 to `most` as the original does.
fn drawn(draws: &mut SplitMix64, mean: f64, most: i32) -> i64 {
    let whole = mean.trunc();
    let more = f64::from(draws.between(0, most)) / f64::from(most) < mean - whole;
    whole as i64 + i64::from(more)
}
