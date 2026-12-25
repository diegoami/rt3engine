//! Towns grow and shrink as each year ends (`docs/evidence/town-change-v1.md`, *Design of
//! the sizes*), by what their industries earned and what trains brought and took. A game
//! begun by an earlier version of the towns' step has none of it.

use super::change::{Change, Plan};
use super::settle::{Class, Town};
use super::Freight;

/// The version of the towns' step from which on their sizes change.
pub(super) const GROWING: u32 = 2;

/// What a load a train brought or took counts for in dollars, what a dollar it was paid,
/// and both together beside what industries took in (`0x004224c8`).
const LOAD: f64 = 6_000.0;
const DOLLAR: f64 = 0.5;
const TRAINS: f64 = 3.5;

/// What trains did for a town in a year. A load is counted as it is paid for, in full for the
/// town it comes to and for the one the train stopped in before (`0x004abf00`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Hauled {
    pub loads: f64,
    pub dollars: f64,
}

/// What a town's size changes by: its industries' revenue and profit in the year, and what
/// trains did.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Year {
    pub took: f64,
    pub earned: f64,
    pub hauled: Hauled,
}

impl Year {
    fn trains(&self) -> f64 {
        TRAINS * (LOAD * self.hauled.loads + DOLLAR * self.hauled.dollars)
    }

    fn add(&mut self, other: &Year) {
        self.took += other.took;
        self.earned += other.earned;
        self.hauled.loads += other.hauled.loads;
        self.hauled.dollars += other.hauled.dollars;
    }

    /// What was left of a dollar, those that trains moved counting as `margin` says.
    fn result(&self, margin: f64) -> f64 {
        let trains = self.trains();
        (margin * trains + self.earned) / f64::max(trains + self.took, 1.0)
    }
}

/// One of the towns, or of the regions, as a year ends.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grower {
    pub size: f64,
    pub year: Year,
    /// How many industries stand in it, whoever has them.
    pub industries: usize,
}

/// By what part each of the towns grows, or each of the regions, which are weighed among
/// themselves (`0x00422320`).
pub fn growth(all: &[Grower], regions: bool) -> Vec<f64> {
    let mut sum = Year::default();
    for one in all {
        sum.add(&one.year);
    }
    let margin = (sum.earned / sum.took.max(1.0) + 0.5).max(0.7);
    let of_all = sum.result(margin);
    let of_one = |one: &Grower| {
        let off = one.year.result(margin).max(-1.0) - of_all;
        let mut growth = (2.5 * off).clamp(-0.7, 1.0) * if regions { 0.05 } else { 0.07 };
        // A large town grows slower, and a small one shrinks slower.
        let hundreds = one.size / 100.0;
        if growth > 0.0 && hundreds > 1.0 {
            growth = growth / hundreds * 0.7 + growth * 0.3;
        } else if growth < 0.0 && hundreds < 1.0 {
            growth = growth * hundreds * 0.7 + growth * 0.3;
        }
        match one.industries {
            0 => growth.max(0.0),
            1 if growth > 0.0 => growth * 0.7,
            1 => growth * 0.5,
            _ => growth,
        }
    };
    all.iter().map(of_one).collect()
}

/// The part of the state that has the towns' sizes.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Growing {
    pub(super) sizes: Vec<f64>,
    /// What trains did in the running year.
    pub(super) hauled: Vec<Hauled>,
}

impl Growing {
    pub(super) fn new(plan: &Plan) -> Growing {
        Growing {
            sizes: plan.sizes.clone(),
            hauled: vec![Hauled::default(); plan.rules.towns.len()],
        }
    }
}

impl Change {
    /// The size of a town now, by its place.
    pub(super) fn size(&self, place: usize) -> f64 {
        let growing = self.growing.as_ref();
        growing.map_or(self.plan.sizes[place], |growing| growing.sizes[place])
    }
}

impl Freight {
    /// The towns' and regions' sizes by their places, in a game where they change.
    pub fn town_sizes(&self) -> Option<&[f64]> {
        let growing = self.change.as_ref()?.growing.as_ref()?;
        Some(&growing.sizes)
    }

    /// What trains did for each town and region in the running year, in such a game.
    pub fn town_hauls(&self) -> Option<&[Hauled]> {
        let growing = self.change.as_ref()?.growing.as_ref()?;
        Some(&growing.hauled)
    }

    /// The place of the town that a station belongs to: the one that owns the land under it,
    /// or the first of all (`0x00480160`). `None` where the sizes do not change.
    pub fn town_of_stop(&self, station: usize) -> Option<usize> {
        let change = self.change.as_ref()?;
        change.growing.as_ref()?;
        let rules = &change.plan.rules;
        let stop = self.stops.list.iter().find(|stop| stop.id == station);
        let owner = stop.and_then(|stop| rules.owners.get(stop.cell));
        let place = owner.and_then(|owner| rules.towns.iter().position(|town| town.id == *owner));
        Some(place.unwrap_or(0))
    }

    /// A load was paid for that came to one town and from another.
    pub fn count_haul(&mut self, from: Option<usize>, to: Option<usize>, loads: f64, dollars: f64) {
        let growing = self.change.as_mut().and_then(|one| one.growing.as_mut());
        let Some(growing) = growing else {
            return;
        };
        for place in [from, to].into_iter().flatten() {
            if let Some(hauled) = growing.hauled.get_mut(place) {
                hauled.loads += loads;
                hauled.dollars += dollars;
            }
        }
    }

    /// The year that ended changes the sizes, before the map gets denser; its books are the
    /// last year's by now. Without money (`paid`) nothing grows, but the year is over.
    pub(super) fn grow_towns(&mut self, change: &mut Change, paid: bool) {
        let plan = &change.plan;
        let Some(growing) = &mut change.growing else {
            return;
        };
        let hauled = std::mem::take(&mut growing.hauled);
        growing.hauled = vec![Hauled::default(); hauled.len()];
        if !paid || plan.moneyless {
            return;
        }
        for regions in [false, true] {
            let alike = |town: &Town| town.region == regions;
            let towns = plan.rules.towns.iter().enumerate();
            let towns: Vec<(usize, &Town)> = towns.filter(|(_, town)| alike(town)).collect();
            let growers = towns.iter().map(|(place, town)| {
                let (took, earned) = self.year_of(plan, town);
                Grower {
                    size: growing.sizes[*place],
                    year: Year {
                        took,
                        earned,
                        hauled: hauled[*place],
                    },
                    industries: self.of_town(plan, town, Class::Industry).count(),
                }
            });
            let growers: Vec<Grower> = growers.collect();
            for ((place, _), grown) in towns.iter().zip(growth(&growers, regions)) {
                growing.sizes[*place] *= 1.0 + grown;
            }
        }
    }

    /// What a town's industries took in and earned last year, whoever has them: those that
    /// make a cargo, with those that went in it, which keep their books.
    fn year_of(&self, plan: &Plan, town: &Town) -> (f64, f64) {
        let all = self.map.buildings.iter().zip(&self.works);
        let counts = |kind: usize| {
            let mut recipes = self.map.kinds[kind].recipes.iter();
            plan.rules.traits[kind].class == Class::Industry
                && recipes.any(|recipe| recipe.output.is_some())
        };
        let own = all.filter(|(placed, _)| placed.town == town.id && counts(placed.kind));
        own.fold((0.0, 0.0), |(took, earned), (_, works)| {
            let revenue = f64::from(works.books.revenue[1]);
            (took + revenue, earned + works.books.profit(1))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn town(size: f64, took: f64, earned: f64, industries: usize) -> Grower {
        Grower {
            size,
            year: Year {
                took,
                earned,
                hauled: Hauled::default(),
            },
            industries,
        }
    }

    #[test]
    fn a_town_grows_by_how_much_better_its_industries_do_than_all() {
        // All: 0.2 of a dollar. The first has 0.3 and the second 0.1.
        let all = [town(100.0, 1e6, 3e5, 2), town(100.0, 1e6, 1e5, 2)];
        let grown = growth(&all, false);
        assert!((grown[0] - 0.1 * 2.5 * 0.07).abs() < 1e-12);
        assert!((grown[1] + 0.1 * 2.5 * 0.07).abs() < 1e-12);
        let regions = growth(&all, true);
        assert!((regions[0] - 0.1 * 2.5 * 0.05).abs() < 1e-12);
    }

    #[test]
    fn size_and_few_industries_hold_it_back() {
        let of = |size, industries| {
            let all = [
                town(size, 1e6, 3e5, industries),
                town(size, 1e6, 1e5, industries),
            ];
            let grown = growth(&all, false);
            [grown[0], grown[1]]
        };
        let full = 0.1 * 2.5 * 0.07;
        let close = |a: [f64; 2], b: [f64; 2]| (0..2).all(|i| (a[i] - b[i]).abs() < 1e-12);
        assert!(close(of(200.0, 2), [full * 0.65, -full]));
        assert!(close(of(50.0, 2), [full, -full * 0.65]));
        assert!(close(of(100.0, 1), [full * 0.7, -full * 0.5]));
        assert!(close(of(100.0, 0), [full, 0.0]));
    }

    #[test]
    fn what_trains_did_counts_beside_the_industries() {
        let mut served = town(100.0, 1e6, 2e5, 2);
        served.year.hauled = Hauled {
            loads: 100.0,
            dollars: 200_000.0,
        };
        let plain = town(100.0, 1e6, 2e5, 2);
        // 3.5 × (6,000 × 100 + 0.5 × 200,000), at 0.2 + 0.5 = 0.7 of a dollar.
        let trains = 2_450_000.0;
        let own = (0.7 * trains + 2e5) / (trains + 1e6);
        let all = (0.7 * trains + 4e5) / (trains + 2e6);
        let grown = growth(&[served, plain], false);
        let expected = f64::clamp(2.5 * (own - all), -0.7, 1.0) * 0.07;
        assert!((grown[0] - expected).abs() < 1e-12 && grown[0] > 0.0);
        assert!(grown[1] < 0.0, "the other falls behind");
    }

    #[test]
    fn growth_has_its_bounds() {
        let all = [town(100.0, 1e6, 9e5, 2), town(100.0, 1e6, -9e5, 2)];
        assert_eq!(growth(&all, false), [0.07, -0.7 * 0.07]);
        assert_eq!(growth(&[], false), [0.0; 0]);
    }

    /// Seven of the 44 towns of *British Isles* as the year before its game ended, and all
    /// others in one: the original's own sums and what it made of them, from a save.
    #[test]
    fn the_originals_sums_give_its_own_growth() {
        let towns = [
            (town(150.8, 2_028_196.9, 691_700.4, 2), 0.024_653_4), // London
            (town(80.1, 1_422_392.4, 535_721.2, 2), 0.038_489_3),  // Dublin
            (town(58.85, 604_999.8, 55_841.4, 2), -0.008_023_1),   // Leeds
            (town(121.0, 95_987.7, -125_918.1, 2), -0.049),        // Birmingham
            (town(36.86, 259_776.6, 69_052.1, 1), 0.013_367),      // Newton
            (town(46.8, 0.0, 0.0, 1), -0.008_604_9),               // Exeter
            (town(24.9, 0.0, 0.0, 0), 0.0),                        // Gloucester
        ];
        let sum = |of: fn(&Year) -> f64| towns.iter().map(|(one, _)| of(&one.year)).sum::<f64>();
        let took = 7_638_258.6 - sum(|year| year.took);
        let earned = 1_196_876.5 - sum(|year| year.earned);
        let mut all: Vec<Grower> = towns.iter().map(|(one, _)| *one).collect();
        all.push(town(40.0, took, earned, 9));
        for ((_, held), own) in towns.iter().zip(growth(&all, false)) {
            assert!((held - own).abs() < 1e-6, "{held} {own}");
        }
    }
}
