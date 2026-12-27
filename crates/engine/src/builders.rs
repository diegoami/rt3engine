//! When a chairman no person plays founds a company, and where a company that no person runs
//! lays its lines (#431, `docs/evidence/rivals-building-v1.md`): which two towns its first
//! line joins, which town the next one, what it may cost, and when it looks again. The
//! numbers are the original's, whose addresses stand beside them; what a session does with
//! them is in `session/builders.rs`.
//!
//! A town is weighed by what it makes and uses in a year, less where it has stations
//! already, and by how far it is.

use crate::rng::SplitMix64;
use crate::services::{along_a_line, Serves, SHED, TOWER};

/// A chairman without a company founds one with more than this in cash (`0x005c8830`).
pub(crate) const FOUNDERS_CASH: i64 = 80_000;
/// Days of a year, by which the original counts.
pub(crate) const YEAR: u32 = 336;
/// Months of 28 days.
pub(crate) const MONTH: u32 = 28;
/// How long a chairman waits after the map has enough companies, and after no line was
/// found (`0x004073a0`).
pub(crate) const ENOUGH_FOR_NOW: u32 = YEAR;
pub(crate) const NOWHERE: u32 = 5 * YEAR;
/// So much longer a company waits that found no town to extend to (`0x004019e0`).
pub(crate) const NO_TOWN: u32 = 90;
/// Fewer companies than this are on a map, with the player's (`0x004073a0`).
pub(crate) const MOST_COMPANIES: usize = 29;

/// How many ways a company looks for in a turn at most, and of how many that it found it
/// takes the best: a first line's (`0x00404ce0`), and one to another town (`0x00406050`).
/// The original looks for 20 and 10 at most. Before the seventh version of these rules it
/// was fewer here.
pub(crate) const FIRST_LINES: [usize; 2] = [5, 3];
pub(crate) const ALL_FIRST_LINES: [usize; 2] = [20, 3];
pub(crate) const ALL_NEXT_LINES: [usize; 2] = [10, 2];
pub(crate) const NEXT_LINES: [usize; 2] = [4, 2];
/// Towns that no line was found to are passed over the next time, so many.
pub(crate) const PASSED_OVER: usize = 10;

/// By the original's 41 characters in percent (`0x005f2d2b` and every 39 bytes after): how
/// readily they found a company, how much of the cash they would spend on a line, how
/// readily they extend a railway, and how readily they buy industry.
const FOUNDS: [i16; 41] = [
    100, 20, 50, 200, 80, 200, 100, 140, 125, 170, 100, 180, 20, 45, 170, 200, 100, 165, 100, 190,
    100, 140, 200, 130, 100, 100, 100, 160, 100, 140, 135, 100, 100, 100, 35, 35, 25, 20, 145, 120,
    130,
];
const SPENDS: [i16; 41] = [
    100, 150, 100, 175, 200, 100, 105, 85, 140, 100, 200, 170, 90, 100, 120, 200, 100, 125, 100,
    155, 100, 115, 100, 145, 120, 100, 100, 100, 100, 100, 140, 100, 100, 175, 100, 145, 100, 140,
    20, 100, 100,
];
const EXTENDS: [i16; 41] = [
    100, 30, 40, 200, 100, 200, 90, 100, 175, 100, 100, 135, 55, 65, 180, 200, 120, 135, 100, 120,
    100, 165, 200, 170, 100, 100, 100, 100, 100, 100, 70, 145, 100, 100, 165, 100, 180, 145, 55,
    115, 120,
];

/// What a chairman is like. Everybody unknown is as the usual one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Traits {
    founds: i16,
    spends: i16,
    extends: i16,
}

impl Traits {
    pub fn of(character: Option<u8>) -> Traits {
        let at = character.map_or(0, usize::from);
        let of = |table: &[i16; 41]| table.get(at).copied().unwrap_or(100);
        Traits {
            founds: of(&FOUNDS),
            spends: of(&SPENDS),
            extends: of(&EXTENDS),
        }
    }
}

/// What a station of each size costs more than a small one, and what a shed and a tower cost,
/// by the original's `.bca` files.
pub(crate) const LARGER: [f64; 3] = [0.0, 50_000.0, 150_000.0];

/// How large a station a town gets from a company (`0x00401000`), by its houses' sizes.
pub(crate) fn station_size(houses: u32) -> usize {
    match houses {
        0..=5 => 0,
        6..=13 => 1,
        _ => 2,
    }
}

/// How far from a town's marker the first part of a line ends there, in terrain cells
/// (`0x00401070`), by how many buildings it has.
pub(crate) fn stub_reach(buildings: usize) -> f64 {
    match buildings {
        0..=49 => 6.4,
        50..=69 => 7.4,
        70..=84 => 8.4,
        _ => 9.4,
    }
}

/// What the sheds and towers along a new line of so many pieces cost (`0x0040414e`): one of
/// each at least.
pub(crate) fn services(pieces: usize, year: i32) -> f64 {
    let of = |serves| along_a_line(serves, pieces, year) as f64;
    of(Serves::Shed) * SHED + of(Serves::Tower) * TOWER
}

/// What a company is charged for a line it lays in so many parts, each with its price
/// (`0x0049af50`): as each is done, for all that was laid so far.
pub(crate) fn charged(parts: &[f64]) -> f64 {
    let after = (1..=parts.len()).rev();
    parts
        .iter()
        .zip(after)
        .map(|(price, times)| price * times as f64)
        .sum()
}

/// Whether a map has room for another company (`0x004073a0`): with so many on so many
/// terrain cells, so many years into the game. The larger the map the more, and the later the
/// fewer. `draw` is from 80 to 120.
pub(crate) fn has_room(
    companies: usize,
    cells: usize,
    years: i32,
    traits: Traits,
    draw: i32,
) -> bool {
    let room = (cells as f64 / 65_000.0 + 2.0) * f64::from(60 - years.clamp(0, 30)) / 60.0;
    let shy = f64::from(200 - traits.founds) / 100.0;
    companies as f64 / room * shy * f64::from(draw) / 100.0 <= 1.0
}

/// How long until a company looks for its next line, in days (`0x004019e0`). `draw` is from
/// 180 to 360, and `None` stands for nobody who runs it.
pub(crate) fn until_the_next(traits: Option<Traits>, draw: i32) -> u32 {
    let days = f64::from(draw);
    let days = match traits {
        Some(traits) => days * f64::from(300 - traits.extends) / 200.0,
        None => days * 2.0,
    };
    days as u32
}

/// Who has a station in a town.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Served {
    /// Stations with a way to another one, whoever has them.
    pub stations: usize,
    /// One of them is the company's own.
    pub own: bool,
    /// One of them is another's that no person runs.
    pub by_rivals: bool,
}

/// What a town is worth to a company (`0x004010f0`), by the loads it makes and uses.
pub(crate) fn worth(loads: f64, served: Served) -> f64 {
    if served.own {
        return 0.0;
    }
    let worth = loads / 30.0 * 400_000.0;
    let shared = worth * 1.5 / (served.stations as f64 + 1.5);
    shared * if served.by_rivals { 1.6 } else { 1.0 }
}

/// A town as one that builds sees it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Town {
    /// Its place among the map's.
    pub place: usize,
    /// In terrain cells.
    pub at: [f64; 2],
    pub worth: f64,
}

fn apart(a: [f64; 2], b: [f64; 2]) -> f64 {
    let [x, z] = [a[0] - b[0], a[1] - b[1]];
    (x * x + z * z).sqrt()
}

/// Two towns for a first line, and how good that would be.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Pair {
    pub towns: [usize; 2],
    pub score: f64,
}

/// The pairs of towns a company weighs for its first line, best first (`0x00404ce0`): what
/// both are worth by the square of the way. Towns near the middle of the map of `size` cells
/// count for up to a quarter more.
pub(crate) fn first_lines(towns: &[Town], size: [f64; 2], draws: &mut SplitMix64) -> Vec<Pair> {
    let middle = size.map(|side| side / 2.0);
    let corner = apart([0.0; 2], middle).max(1.0);
    let worth: Vec<f64> = towns
        .iter()
        .map(|town| {
            let draw = f64::from(draws.between(70, 130)) / 100.0;
            let central = (1.0 - apart(town.at, middle) / corner + 4.0) / 4.0;
            town.worth * draw * central
        })
        .collect();
    let mut pairs = Vec::new();
    for (a, from) in towns.iter().enumerate() {
        for (b, to) in towns.iter().enumerate().skip(a + 1) {
            let sides = [0, 1].map(|axis| (from.at[axis] - to.at[axis]).abs());
            let way = apart(from.at, to.at) as i64;
            if worth[a] <= 0.0 || worth[b] <= 0.0 || sides[0] + sides[1] >= 120.0 || way <= 18 {
                continue;
            }
            // A very short line brings little.
            let way = if way < 37 { way / 4 + 22 } else { way };
            if way < 100 {
                pairs.push(Pair {
                    towns: [from.place, to.place],
                    score: worth[a] * worth[b] / (way * way) as f64,
                });
            }
        }
    }
    pairs.sort_by(|a, b| {
        let order = b.score.total_cmp(&a.score);
        order.then_with(|| a.towns.cmp(&b.towns))
    });
    pairs
}

/// A town for the next line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Next {
    pub place: usize,
    pub worth: f64,
    /// The same by the way to it.
    pub rate: f64,
}

/// The town a company tries next for a later line, of those in the order of the map's list
/// (`0x004064c0`). The original sets what a town is worth against what the best so far is
/// worth *by the way*, and where one that would be better was `tried` in this look, or
/// `failed` in the last, it looks no farther. Only if it has none then it goes through them
/// again without minding the last look.
pub(crate) fn pick(towns: &[Next], tried: &[usize], failed: &[usize]) -> Option<Next> {
    let through = |failed: &[usize]| {
        let mut best: Option<Next> = None;
        for town in towns {
            if town.worth <= best.map_or(0.0, |best| best.rate) {
                continue;
            }
            if tried.contains(&town.place) || failed.contains(&town.place) {
                break;
            }
            best = Some(*town);
        }
        best
    };
    through(failed).or_else(|| through(&[]))
}

/// The towns a company weighs for its next line, best first, by how far each is from the
/// nearest of its stations.
pub(crate) fn next_towns(
    towns: &[Town],
    stations: &[[f64; 2]],
    draws: &mut SplitMix64,
) -> Vec<Next> {
    let mut found = weighed_towns(towns, stations, draws);
    found.sort_by(|a, b| {
        let order = b.rate.total_cmp(&a.rate);
        order.then_with(|| a.place.cmp(&b.place))
    });
    found
}

/// The same in the order they are given in (`0x00406050`).
pub(crate) fn weighed_towns(
    towns: &[Town],
    stations: &[[f64; 2]],
    draws: &mut SplitMix64,
) -> Vec<Next> {
    let mut found = Vec::new();
    for town in towns {
        let draw = f64::from(draws.between(80, 120)) / 100.0;
        let ways = stations.iter().map(|at| apart(*at, town.at));
        let way = ways.fold(f64::INFINITY, f64::min);
        if town.worth <= 0.0 || way >= 121.0 {
            continue;
        }
        let way = way as i64;
        let far = if way > 50 {
            (120 - way) as f64 / 70.0
        } else {
            1.0
        };
        let worth = town.worth * draw * far;
        if worth > 0.0 {
            found.push(Next {
                place: town.place,
                worth,
                rate: worth * 30.0 / (way.max(8) + 13) as f64,
            });
        }
    }
    found
}

/// What a company that would extend its railway has (`0x00406050`).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Means {
    pub cash: f64,
    /// Its stations with a way to another.
    pub stations: usize,
    /// Whether the bank would give it a bond now, and its rating with $1,000,000 more.
    pub bonds: bool,
    pub rating: i32,
    /// What it earned last year, the year before, and since its founding, for one that is
    /// two years old.
    pub earned: Option<[f64; 3]>,
    /// How far the map has rivals extend their railways: 0 furthest, 2 least.
    pub reach: u8,
    pub traits: Option<Traits>,
}

/// What it may spend.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Budget {
    /// Cash, and what the bank gives a small company for it.
    cash: f64,
    /// So much more it overdraws its account by.
    credit: f64,
    /// What a line may cost for what the town is worth by the way.
    per_rate: f64,
}

impl Budget {
    /// `None` for one that does not extend its railway now: with too little, or with as many
    /// stations as the map lets it have.
    pub fn of(means: &Means) -> Option<Budget> {
        const LEAST: f64 = 400_000.0;
        let most = match means.reach {
            0 => 25,
            1 => 21,
            _ => 16,
        };
        let spends = means
            .traits
            .map_or(1.0, |t| f64::from(t.spends + 200) / 300.0);
        let mut cash = (means.cash * spends).trunc();
        if means.stations < 4 && cash > 50_000.0 && means.bonds {
            cash += match means.rating + i32::from(means.stations < 3) {
                ..5 => 0.0,
                5 => 400_000.0,
                6 => 800_000.0,
                7 => 1_200_000.0,
                8 => 1_600_000.0,
                _ => 2_000_000.0,
            };
        }
        if cash < LEAST || means.stations >= most {
            return None;
        }
        let mut credit = 150_000.0;
        if let Some([last, before, ever]) = means.earned {
            if ever > 5_000.0 && last > 80_000.0 && before > 80_000.0 {
                credit = if means.stations < 4 {
                    500_000.0
                } else {
                    350_000.0
                };
                if last > 250_000.0 && before > 250_000.0 {
                    credit *= 1.7;
                }
            }
        }
        credit *= match means.reach {
            0 => 1.35,
            1 => 1.0,
            _ => 0.8,
        };
        if !means.bonds {
            credit = -100_000.0;
        }
        let mut per_rate = 9.0 / (means.stations as f64 + 9.0) * (cash + 2_000_000.0) / 2_500_000.0;
        per_rate *= means
            .traits
            .map_or(1.0, |t| f64::from(t.extends + 900) / 1_000.0);
        per_rate *= match means.reach {
            0 => 1.25,
            1 => 1.12,
            _ => 1.0,
        };
        per_rate *= 17.0;
        per_rate *= match cash {
            cash if cash > 9_000_000.0 => 2.5,
            cash if cash > 5_000_000.0 => 2.0,
            cash if cash > 2_500_000.0 => 1.5,
            cash if cash > 1_500_000.0 => 1.25,
            cash if cash > 1_100_000.0 => 1.1,
            _ => 1.0,
        };
        per_rate *= match means.stations {
            ..3 => 1.7,
            3 => 1.3,
            _ => 1.0,
        };
        Some(Budget {
            cash,
            credit,
            per_rate,
        })
    }

    /// The most a line to a town may cost, or `None` for one that is worth none.
    pub fn most(&self, town: &Next) -> Option<f64> {
        const LEAST: f64 = 500_000.0;
        let most = town.rate * self.per_rate;
        (most > LEAST).then(|| most.min(self.cash + self.credit))
    }

    /// Whether so much is left that it is not saving for the next line.
    pub fn is_ample(&self) -> bool {
        self.cash > 1_000_000.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const USUAL: Traits = Traits {
        founds: 100,
        spends: 100,
        extends: 100,
    };

    fn town(place: usize, x: f64, worth: f64) -> Town {
        Town {
            place,
            at: [x, 50.0],
            worth,
        }
    }

    #[test]
    fn a_map_has_room_for_as_many_companies_as_it_is_large() {
        let cells = 256 * 256;
        let room = |companies, years| has_room(companies, cells, years, USUAL, 100);
        assert!(room(3, 0) && !room(4, 0));
        // Thirty years on for half as many, and no fewer later.
        assert!(room(1, 30) && !room(2, 30));
        assert_eq!(room(1, 30), room(1, 90));
        assert!(has_room(6, 4 * cells, 0, USUAL, 100));
        // One who founds readily does it beside more others, and one who does not alone.
        let traits = |character| Traits::of(Some(character));
        assert!(has_room(20, cells, 0, traits(3), 120));
        assert!(!has_room(2, cells, 0, traits(1), 100));
        assert_eq!(Traits::of(None), USUAL);
        assert_eq!(Traits::of(Some(200)), USUAL);
    }

    #[test]
    fn a_company_looks_for_a_line_once_in_half_a_year_to_a_year() {
        assert_eq!(until_the_next(Some(USUAL), 180), 180);
        assert_eq!(until_the_next(Some(Traits::of(Some(3))), 180), 90);
        assert_eq!(until_the_next(None, 180), 360);
    }

    #[test]
    fn a_town_with_stations_is_worth_less_and_one_of_its_own_nothing() {
        let of = |stations, own, by_rivals| {
            worth(
                30.0,
                Served {
                    stations,
                    own,
                    by_rivals,
                },
            )
        };
        assert_eq!(of(0, false, false), 400_000.0);
        assert_eq!(of(1, false, false), 240_000.0);
        assert_eq!(of(1, false, true), 384_000.0);
        assert_eq!(of(2, true, false), 0.0);
    }

    #[test]
    fn a_first_line_joins_two_good_towns_that_are_near() {
        let towns = [
            town(0, 10.0, 100_000.0),
            town(1, 20.0, 900_000.0),
            town(2, 50.0, 300_000.0),
            town(3, 90.0, 300_000.0),
            town(4, 60.0, 0.0),
        ];
        let pairs = first_lines(&towns, [100.0; 2], &mut SplitMix64::new(1));
        let named: Vec<[usize; 2]> = pairs.iter().map(|pair| pair.towns).collect();
        // The largest two are 30 cells apart. The first two are too near for a line, and the
        // last has nothing.
        assert_eq!(named[0], [1, 2]);
        assert!(!named.contains(&[0, 1]));
        assert!(!named.iter().flatten().any(|place| *place == 4));
        assert!(pairs.windows(2).all(|two| two[0].score >= two[1].score));
        // The same draws give the same.
        assert_eq!(
            pairs,
            first_lines(&towns, [100.0; 2], &mut SplitMix64::new(1))
        );
    }

    #[test]
    fn the_next_line_goes_to_a_town_that_is_worth_the_way() {
        let towns = [
            town(0, 40.0, 300_000.0),
            town(1, 90.0, 400_000.0),
            town(2, 200.0, 9_000_000.0),
        ];
        let found = next_towns(
            &towns,
            &[[10.0, 50.0], [20.0, 50.0]],
            &mut SplitMix64::new(1),
        );
        let places: Vec<usize> = found.iter().map(|next| next.place).collect();
        assert_eq!(places, [0, 1], "the last is too far");
        let rate = found[0].worth * 30.0 / 33.0;
        assert!((found[0].rate - rate).abs() < 1e-6);
        // 70 cells: five sevenths of what it is worth nearer.
        assert!(found[1].worth < 400_000.0 * 1.2 * 5.0 / 7.0 + 1.0);
    }

    /// The towns stand in the list's order, and a town's place is its number.
    #[test]
    fn the_original_ends_its_search_at_a_town_it_has_tried() {
        let one = |place, worth, rate| Next { place, worth, rate };
        // The second is the best by the way. The third is worth more than that says of the
        // second, and takes its place; the fourth is not worth that.
        let towns = [
            one(0, 300.0, 200.0),
            one(1, 500.0, 400.0),
            one(2, 450.0, 100.0),
            one(3, 90.0, 80.0),
        ];
        let at = |tried: &[usize], failed: &[usize]| pick(&towns, tried, failed).map(|t| t.place);
        assert_eq!(at(&[], &[]), Some(2));
        // At the third the search ends now, with what stands before it.
        assert_eq!(at(&[2], &[]), Some(1));
        assert_eq!(at(&[2, 1], &[]), Some(0));
        // At the first at once, whatever comes after it.
        assert_eq!(at(&[2, 1, 0], &[]), None);
        assert_eq!(at(&[0], &[]), None);
        // One that failed in the last look ends it too, but not the second time through.
        assert_eq!(at(&[], &[1]), Some(0));
        assert_eq!(at(&[], &[0]), Some(2));
        assert_eq!(at(&[2], &[0]), Some(1));
        // One that would not be better ends nothing.
        assert_eq!(at(&[3], &[]), Some(2));
    }

    #[test]
    fn a_line_costs_no_more_than_there_is_and_the_bank_gives() {
        let means = Means {
            cash: 500_000.0,
            stations: 2,
            bonds: true,
            rating: 6,
            earned: None,
            reach: 1,
            traits: Some(USUAL),
        };
        let next = |rate| Next {
            place: 0,
            worth: 0.0,
            rate,
        };
        let budget = Budget::of(&means).expect("it has the money");
        // $500,000 of its own, $1,200,000 of bonds, and $150,000 overdrawn.
        assert_eq!(budget.most(&next(1e9)), Some(1_850_000.0));
        assert!(budget.is_ample());
        // A town that is worth little is left out, and one worth more bears its price alone.
        assert_eq!(budget.most(&next(5_000.0)), None);
        assert!(budget.most(&next(20_000.0)).expect("a line") < 1_000_000.0);
        // With four stations it has what it has.
        let four = Means {
            stations: 4,
            ..means
        };
        assert_eq!(Budget::of(&four).unwrap().most(&next(1e9)), Some(650_000.0));
        // It earned well for two years: it may owe more.
        let earning = Means {
            earned: Some([300_000.0, 300_000.0, 700_000.0]),
            ..four
        };
        assert_eq!(
            Budget::of(&earning).unwrap().most(&next(1e9)),
            Some(500_000.0 + 350_000.0 * 1.7)
        );
        let without = Means {
            bonds: false,
            ..four
        };
        assert_eq!(
            Budget::of(&without).unwrap().most(&next(1e9)),
            Some(400_000.0)
        );
        // Two companies of the original's *Germantown*, whose rating with $1,000,000 more is
        // nothing: one to which the bank would lend, and one to which it would not.
        for (cash, bonds, most) in [(496_276.0, true, 646_276.0), (470_334.0, false, 370_334.0)] {
            let looked = Means {
                cash,
                bonds,
                rating: 0,
                stations: 2,
                ..means
            };
            assert_eq!(Budget::of(&looked).unwrap().most(&next(1e9)), Some(most));
        }
        // Nothing with less than $400,000, nor with as many stations as the map lets it have.
        let poor = Means {
            cash: 399_000.0,
            ..four
        };
        assert!(Budget::of(&poor).is_none());
        for (reach, most) in [(0, 25), (1, 21), (2, 16)] {
            let with = |stations| Means {
                stations,
                reach,
                ..means
            };
            assert!(Budget::of(&with(most)).is_none());
            assert!(Budget::of(&with(most - 1)).is_some());
        }
        // One who spends readily counts on more than there is.
        let bold = Means {
            traits: Some(Traits::of(Some(4))),
            ..four
        };
        let more = Budget::of(&bold).unwrap().most(&next(1e9)).unwrap();
        assert!((more - (500_000.0 * 400.0 / 300.0 + 150_000.0)).abs() < 2.0);
    }

    /// What the pieces of each part of five of the original's lines keep as paid, in the order
    /// they were laid, and what the track stands at in the books of the company: four first
    /// lines and one that left a railway, from saves of *Germantown*.
    #[test]
    fn a_line_is_charged_for_all_that_was_laid_as_each_part_is_done() {
        assert_eq!(charged(&[1.0, 10.0, 100.0, 1_000.0]), 1_234.0);
        assert_eq!(charged(&[500.0]), 500.0, "one part is paid once");
        let lines: [(&[f64], f64); 5] = [
            (&[75_425.0, 27_028.0, 71_848.0, 232_922.0], 771_934.0),
            (&[81_739.0, 30_539.0, 174_155.0, 149_083.0], 914_635.0),
            (&[52_643.0, 54_524.0, 197_420.0, 107_443.0], 876_193.0),
            (&[96_180.0, 25_178.0, 148_001.0, 389_572.0], 1_148_538.0),
            (&[73_798.0, 116_140.0, 134_683.0], 586_679.0),
        ];
        for (parts, books) in lines {
            let off = charged(parts) / books - 1.0;
            assert!(off.abs() < 0.02, "{books}: {off}");
        }
    }

    #[test]
    fn a_town_gets_a_station_by_its_houses_and_a_line_its_sheds_and_towers() {
        let sizes = [0, 5, 6, 13, 14, 90].map(station_size);
        assert_eq!(sizes, [0, 0, 1, 1, 2, 2]);
        let reaches = [6, 49, 50, 69, 70, 84, 85].map(stub_reach);
        assert_eq!(reaches, [6.4, 6.4, 7.4, 7.4, 8.4, 8.4, 9.4]);
        // The four first lines: one of each, and two towers along the longest.
        let of = |pieces| services(pieces, 1850);
        assert_eq!([120, 172, 126, 212].map(of), [130e3, 130e3, 130e3, 160e3]);
        // Towers stand every 37 miles, later every 30, and sheds every 47.
        assert_eq!([207, 208].map(of), [130e3, 160e3]);
        assert_eq!([263, 264].map(of), [160e3, 260e3]);
        assert_eq!(services(168, 1949), 130e3);
        assert_eq!(services(168, 1950), 160e3);
    }
}
