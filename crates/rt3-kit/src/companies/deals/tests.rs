use super::*;
use crate::companies::{i32_at, read, speed_to_date};

const START: i32 = (1_850 * 12) * 28 * 1_440;

fn market(year: u16, month: u8, day: u8, economy: usize) -> Market {
    let days = (i32::from(year) * 12 + i32::from(month) - 1) * 28 + i32::from(day) - 1;
    Market {
        year,
        month,
        day,
        minutes: days * 1_440,
        economy,
        prime_rate: Market::prime_in(economy),
        share_price_factor: 1.0,
        credit_effect: 0,
        prime_effect: 0,
    }
}

/// A company of $1.1M, the year it is founded.
fn company() -> Finance {
    Finance::founded(1, 1850, START, &Founding::of(100_000))
}

#[test]
fn a_power_is_the_librarys_to_a_part_in_a_billion() {
    for base in [0.05, 0.5, 1.0, 1.75, 5.1, 40.0, 1_234.5] {
        let (own, library) = (power(base, 0.33), f64::powf(base, 0.33));
        assert!((own - library).abs() <= library * 1e-12, "{base} {own}");
    }
    assert_eq!(power(0.0, 0.33), 0.0);
}

/// The two foundings that are on record: *British Isles* in the control save, and
/// *Go West!* on Easy, whose company shows $2,720K.
#[test]
fn a_company_is_founded_as_on_record() {
    let isles = Founding::of(100_000);
    assert_eq!((isles.own, isles.outside), (100_000, 1_000_000));
    assert_eq!((isles.shares, isles.first_price), (20_000, 55.0));
    assert_eq!((isles.founders, isles.paid), (2_000, 110_000));
    assert_eq!(isles.cash, 1_100_000);
    let west = Founding::of(250_000);
    assert_eq!(west.outside, 2_500_000);
    assert_eq!((west.shares, west.first_price), (40_000, 68.75));
    assert_eq!((west.founders, west.paid), (4_000, 272_000));
    assert_eq!(west.cash, 2_720_000);
    // The public puts in four million at most.
    let rich = Founding::of(400_000);
    assert_eq!(
        (rich.outside, rich.shares, rich.cash),
        (4_000_000, 80_000, 4_400_000)
    );
}

#[test]
fn a_young_company_borrows_at_four_points_over_prime_and_not_without_end() {
    let mut company = company();
    let now = market(1850, 6, 1, 2);
    assert_eq!(company.credit_rating(&now, 0), 6);
    assert_eq!(company.bond_rate(&now, BOND), 0.11);
    company.issue_bond(&now, BOND, BOND_YEARS);
    assert_eq!(company.cash(), 1_100_000.0 + 490_000.0);
    assert_eq!(company.debt(), 500_000.0);
    assert_eq!(company.line(Line::MiscCosts, 0), Some(-10_000.0));
    assert_eq!(company.bonds[0].due_year, 1_880);
    // A quarter's interest.
    company.settle_bonds();
    let interest = company.line(Line::Interest, 0).unwrap();
    assert!(
        (interest + 500_000.0 * 0.11 / 4.0).abs() < 0.01,
        "{interest}"
    );
    // It has earned nothing yet that would cover the interest.
    assert_eq!(company.credit_rating(&now, 0), 3);
    company.issue_bond(&now, BOND, BOND_YEARS);
    // Events that help the credit help here.
    let helped = Market {
        credit_effect: 10,
        ..now
    };
    assert_eq!(company.credit_rating(&helped, 0), 10);
    let cash = company.cash();
    company.repay_bond(0, true);
    assert_eq!(company.cash(), cash - 510_000.0);
    company.repay_bond(0, false);
    assert_eq!(company.cash(), cash - 1_010_000.0);
}

#[test]
fn an_issue_lowers_the_price_and_a_purchase_raises_it() {
    let mut company = company();
    let now = market(1850, 3, 1, 2);
    company.refresh_price(&now);
    assert_eq!((company.share_price, company.block()), (55.0, 1_000));
    let price = company.issue_price(&now, 1_000);
    assert!((50..55).contains(&price), "{price}");
    company.issue_shares(&now, 1_000);
    assert_eq!(company.share_price as i64, price);
    assert_eq!(company.shares, 21_000);
    let proceeds = (price * 1_000) as f64;
    assert_eq!(company.cash(), 1_100_000.0 + proceeds * 0.95);
    assert!(!company.issued_twice(&now));
    company.issue_shares(&now, 1_000);
    assert!(company.issued_twice(&now));
    assert!(company.issued_twice(&market(1851, 2, 28, 2)));
    assert!(!company.issued_twice(&market(1851, 3, 1, 2)));
    let price = company.buy_back_price(&now, 1_000);
    assert!(price > company.share_price as i64);
    company.buy_back(&now, 1_000);
    assert_eq!(company.shares, 21_000);
}

#[test]
fn the_board_bounds_the_dividend_and_stops_one_the_cash_does_not_bear() {
    let mut company = company();
    let march = market(1850, 3, 1, 2);
    // A twentieth of what the shares were sold for, and a quarter more.
    let most = f64::from(company.most_dividend(&march));
    assert!((most - 55.0 * 0.05 * 1.25).abs() < 0.01, "{most}");
    assert_eq!(
        company.settle_dividend(&march),
        Dividend::Paid {
            share: 0.125,
            all: 2_500.0
        }
    );
    assert_eq!(company.cash(), 1_097_500.0);
    // It is no cost.
    assert_eq!(company.profit(0), Some(0.0));
    company.set_balance(Line::Cash, 4_000.0);
    let said = company.settle_dividend(&march);
    assert!(
        matches!(said, Dividend::Cut { rate, .. } if rate < 0.2),
        "{said:?}"
    );
    company.dividend_rate = 0.5;
    company.set_balance(Line::Cash, -5_000.0);
    assert_eq!(company.settle_dividend(&march), Dividend::Suspended);
    assert_eq!(company.dividend_rate, 0.0);
}

#[test]
fn a_bond_is_repaid_as_its_year_begins_and_dear_stock_is_split() {
    let mut company = company();
    company.issue_bond(&market(1850, 6, 1, 2), BOND, 2);
    company.set_balance(Line::Cash, 6_000_000.0);
    let (due, into) = company.turn_the_year(&market(1851, 1, 1, 2));
    assert_eq!(due, 0);
    assert_eq!(company.overhead_and_salary(), (1_000, 10_000));
    assert!(into >= 2, "{into}");
    assert_eq!(company.shares, 20_000 * into);
    assert_eq!(company.first_share_price, 55.0 / into as f32);
    assert!(company.share_price <= 100.0, "{}", company.share_price);
    let (due, _) = company.turn_the_year(&market(1852, 1, 1, 2));
    assert_eq!((due, company.debt()), (1, 0.0));
    assert_eq!(company.cash(), 5_500_000.0);
}

#[test]
fn a_maps_company_has_its_past_three_years_back() {
    let mut map = company();
    map.pay(Line::MiscRevenue, 6_000_000.0);
    map.turn_the_year(&market(1851, 1, 1, 2));
    map.pay(Line::MiscRevenue, 400_000.0);
    let past = |company: &Finance| {
        [0, 1, 2, 3, 4].map(|ago| company.line(Line::MiscRevenue, ago).unwrap_or(0.0))
    };
    let mut taken = map.taken_over_turned(1993, 0);
    assert_eq!(past(&taken), [0.0, 0.0, 0.0, 400_000.0, 6_000_000.0]);
    assert_eq!((taken.cash(), taken.founded_year), (map.cash(), 1993));
    assert_eq!(taken.line(Line::Cash, 2), Some(map.cash()));
    assert_eq!(taken.line_lifetime(Line::MiscRevenue), 0.0);
    // What the maker of the map gave it does not raise its first own year's overhead.
    taken.turn_the_year(&market(1994, 1, 1, 2));
    assert_eq!(taken.overhead_and_salary().0, 1_000);
    // By the rules before it did.
    let mut before = map.taken_over_running(1993, 0);
    before.turn_the_year(&market(1994, 1, 1, 2));
    assert!(before.overhead_and_salary().0 > 100_000);
}

#[test]
fn bankruptcy_takes_two_bad_years_and_halves_the_debt() {
    let mut company = company();
    let now = market(1852, 2, 1, 2);
    assert!(!company.lost_two_years(1851), "it is a year old");
    company.issue_bond(&now, BOND, BOND_YEARS);
    company.note(Line::MiscCosts, -50_000.0);
    company.turn_the_year(&market(1851, 1, 1, 2));
    company.note(Line::MiscCosts, -50_000.0);
    company.turn_the_year(&market(1852, 1, 1, 2));
    assert!(company.lost_two_years(1852));
    let shares = company.shares;
    company.declare_bankruptcy(&now);
    assert_eq!((company.cash(), company.debt()), (0.0, 250_000.0));
    assert_eq!(company.shares, shares * 3 / 2);
    assert_eq!(company.credit_rating(&now, 0), 0);
    company.set_balance(Line::Cash, -80_000.0);
    company.declare_bankruptcy(&now);
    assert_eq!(company.cash(), -40_000.0);
}

impl Finance {
    fn overhead_and_salary(&self) -> (i32, i32) {
        (self.yearly_overhead, self.chairman_salary)
    }

    /// The record as it was as a year ended: the pages after it torn out, and the
    /// splits since taken back.
    fn as_of(&self, years_ago: usize, split: f64, salary: f64, performance: f64) -> Finance {
        let mut then = self.clone();
        for years in &mut then.ledger {
            years.copy_within(years_ago.., 0);
        }
        for line in [28, 29, 30, 31, 32, 35] {
            for value in &mut then.ledger[line] {
                *value *= split;
            }
        }
        // More were issued since: the book value a share tells how many there were.
        let shares = then.book_value(0).unwrap() / then.ledger[29][0];
        then.shares = (shares / 1_000.0).round() as i32 * 1_000;
        then.first_share_price *= split as f32;
        then.chairman_salary = salary as i32;
        then.performance = performance as i32;
        then
    }
}

fn played() -> Option<Vec<Finance>> {
    let Ok(home) = std::env::var("RT3_HOME") else {
        eprintln!("RT3_HOME unset; skipping the check of a game played for eight years");
        return None;
    };
    let path = std::path::Path::new(&home).join("Data/Tutorial/Tutorial_2.gmp");
    let records = read(&std::fs::read(path).unwrap()).unwrap().records;
    let read = records.iter().map(|record| Finance::read(record).unwrap());
    Some(read.collect())
}

/// The second tutorial map is a game of eight years with two companies. Its books
/// hold the overhead of each year, and the formula gives every one to the dollar.
#[test]
fn the_overhead_of_every_year_of_a_played_map_is_the_formulas() {
    let Some(companies) = played() else { return };
    let mut years = 0;
    for finance in &companies {
        // January to April of 1879, and seven years that are finished.
        for ago in 0..(1_879 - usize::from(finance.founded_year)) {
            let turned = finance.as_of(ago, 1.0, 0.0, 0.0);
            let overhead = f64::from(turned.next_overhead(1_879 - ago as u16));
            let part = if ago == 0 { 4.0 / 12.0 } else { 1.0 };
            let booked = -finance.line(Line::Overhead, ago).unwrap();
            assert!(
                (booked - overhead * part).abs() < 0.5,
                "{ago}: {booked} {overhead}"
            );
            years += 1;
        }
        assert_eq!(finance.next_overhead(1_879), finance.yearly_overhead);
    }
    assert_eq!(years, 15);
}

/// The same for how the chairman did in each year and the salary that followed: both
/// are in the books, and all fifteen of each are the formula's. No bonus was paid in
/// any of them, so that one is only read.
#[test]
fn the_salary_of_every_year_of_a_played_map_is_the_formulas() {
    let Some(companies) = played() else { return };
    let mut reviewed = 0;
    for finance in &companies {
        for ago in (1..=1_879 - usize::from(finance.founded_year)).rev() {
            let year = 1_879 - ago as u16;
            // One was split three for one as 1877 began and two for one as 1879 did,
            // the other two for one as 1879 did.
            let split = if finance.founded_year == 1_871 && year <= 1_876 {
                6.0
            } else {
                2.0
            };
            let before = |line: usize| finance.ledger[line][ago + 1];
            let first = year == finance.founded_year;
            let salary = if first { 10_000.0 } else { before(LINE_SALARY) };
            let performance = if first { 0.0 } else { before(LINE_PERFORMANCE) };
            let mut then = finance.as_of(ago, split, salary, performance);
            // The price of that day is in the books: the trades of the time are not.
            let price = then.ledger[LINE_SHARE_PRICE][0];
            let now = market(year, 12, 28, 2);
            then.trade_pressure = 0.0;
            let own = then.computed_share_price(&now).unwrap();
            let factor = price / own;
            let now = Market {
                share_price_factor: factor,
                ..now
            };
            then.review(&now, |_, high| high);
            let [_, _, performance, salary] = finance.figures(ago).unwrap();
            assert_eq!(f64::from(then.performance), performance, "{year}");
            assert_eq!(f64::from(then.chairman_salary), salary, "{year}");
            reviewed += 1;
        }
    }
    assert_eq!(reviewed, 15);
}

/// The credit rating and the share price of each of the fifteen years hang on the state
/// of the economy, which the map does not keep. The ratings alone leave one state for
/// 1872 to 1874, 1877 and 1878; the other three are chosen by the prices too. These give all fifteen ratings, and all the prices but one to
/// two dollars. The one bought back a fifth of its stock that year, and what trades did
/// to the price is not kept either.
#[test]
fn one_economy_a_year_gives_both_companies_ratings_and_prices() {
    let Some(companies) = played() else { return };
    let mut off = Vec::new();
    for (year, economy) in (1_871..1_879_u16).zip([2, 3, 4, 4, 3, 2, 1, 1]) {
        let ago = usize::from(1_879 - year);
        let now = market(year, 12, 28, economy);
        for one in companies.iter().filter(|one| one.founded_year <= year) {
            let split = if one.founded_year == 1_871 && year <= 1_876 {
                6.0
            } else {
                2.0
            };
            let mut then = one.as_of(ago, split, 0.0, 0.0);
            // The bonds of the time: those of 1872, 1874 and 1876 are still there in the
            // one; the other's are gone, and its rate is not known.
            then.bonds
                .retain(|bond| bond.due_year - 30 <= i32::from(year));
            let rates = if then.bonds.is_empty() && then.debt() > 0.0 {
                (7..=12).map(Some).collect()
            } else {
                vec![None]
            };
            let stored = then.ledger[LINE_CREDIT_RATING][0];
            let fits = rates.into_iter().any(|rate: Option<i32>| {
                if let Some(percent) = rate {
                    then.bonds = vec![Bond {
                        principal: then.debt() as i32,
                        due_year: 0,
                        rate: percent as f32 / 100.0,
                    }];
                }
                f64::from(then.credit_rating(&now, 0)) == stored
            });
            assert!(fits, "{year}: rated {stored}");
            then.trade_pressure = 0.0;
            let price = then.computed_share_price(&now).unwrap();
            off.push(price - (then.ledger[LINE_SHARE_PRICE][0]).round());
        }
    }
    let far = off.iter().filter(|off| off.abs() > 2.0).count();
    assert_eq!((off.len(), far), (15, 1), "{off:?}");
}

/// The same map holds the mean speed of each year, of all that was hauled, of express
/// and of freight, and the one since the founding, which the formula gives.
#[test]
fn the_speeds_since_the_founding_of_a_played_map_are_the_formulas() {
    const SPEED: usize = 38;
    let Some(companies) = played() else { return };
    for finance in &companies {
        let founded = usize::from(finance.founded_year);
        for line in SPEED..SPEED + 3 {
            let mut speed = 0.0;
            for year in founded..1_879 {
                let of_year = finance.ledger[line][1_879 - year];
                speed = speed_to_date(speed, of_year, (year - founded) as i32);
            }
            let held = finance.lifetime[line];
            assert!((held - speed).abs() < 1e-4, "{line}: {held} {speed}");
        }
    }
    // A year without any haul changes nothing, and the first that has one is taken whole.
    assert_eq!(speed_to_date(20.0, 0.0, 5), 20.0);
    assert_eq!(speed_to_date(0.0, 12.0, 5), 12.0);
}

/// Every company of the shipped maps holds the pieces of track that stand there as its
/// own, by single, double and in between, and those of its territories come to the same.
/// Two single ones are a mile. Which territory each lies in says no map: they were
/// divided anew after the track was laid.
#[test]
fn the_track_companies_hold_is_what_stands_on_the_maps() {
    use crate::rail::{self, TrackLayout};
    let Ok(home) = std::env::var("RT3_HOME") else {
        eprintln!("RT3_HOME unset; skipping the count of the maps' track");
        return;
    };
    let mut companies = 0;
    for dir in ["maps", "Data/Tutorial"] {
        for entry in std::fs::read_dir(std::path::Path::new(&home).join(dir)).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|kind| kind != "gmp") {
                continue;
            }
            let bytes = std::fs::read(&path).unwrap();
            let track = rail::track(&bytes).unwrap().records;
            for record in &read(&bytes).unwrap().records {
                let finance = Finance::read(record).unwrap();
                let mut stands = [0; 3];
                for piece in track.iter().map(|one| rail::track_state(one).unwrap()) {
                    if u32::from(piece.owner) == finance.id {
                        stands[match piece.layout {
                            TrackLayout::Single => 0,
                            TrackLayout::Double => 1,
                            TrackLayout::Transition => 2,
                        }] += 1;
                    }
                }
                let held = [0x7664, 0x7668, 0x766c].map(|at| i32_at(&record.data, at).unwrap());
                companies += i32::from(stands != [0; 3]);
                if path.ends_with("War Effort.gmp") {
                    // The one map where a company's counters are off, by 27 pieces of 6,296.
                    let off = [0, 1, 2].map(|kind| (held[kind] - stands[kind]).abs());
                    assert!(off == [0; 3] || off == [27, 1, 1], "{off:?}");
                    continue;
                }
                assert_eq!(held, stands, "{path:?}");
                let lands = finance.territories.iter();
                let sum = lands.fold([0; 3], |sum: [i32; 3], land| {
                    [0, 1, 2].map(|kind| sum[kind] + land.track_pieces[kind])
                });
                assert_eq!(sum, stands, "{path:?}");
                if path.ends_with("Tutorial_2.gmp") {
                    assert_eq!(finance.ledger[37][0], f64::from(held[0]) / 2.0);
                }
            }
        }
    }
    assert_eq!(companies, 19);
}

/// The original's window in May 1864, for a founder with $500,000 in cash, 2,000 shares, and
/// shareholders who thought -34 of them, and the company it made
/// (`docs/evidence/without-a-company-v1.md`).
#[test]
fn a_second_company_is_founded_by_the_founders_name() {
    let own = Range::own(541_000);
    assert_eq!((own.least, own.most, own.step), (80_000, 540_000, 10_000));
    assert_eq!(Range::outside_for(540_000, -34).most, 3_500_000);
    assert_eq!(Range::outside(540_000).most, 4_000_000);
    let founding = Founding::chosen_by(541_000, -34, 540_000, 3_500_000);
    let founding = founding.expect("as it was offered");
    assert_eq!((founding.shares, founding.first_price), (80_000, 50.5));
    assert_eq!((founding.founders, founding.paid), (11_000, 550_000));
    assert_eq!(founding.cash, 4_000_000);
    // And the first one of *British Isles*, with the least and the most of each.
    assert_eq!(Range::outside(80_000).least, 400_000);
    assert_eq!(Range::outside(80_000).most, 800_000);
    assert_eq!(Founding::chosen(100_000, 80_000, 435_000), None);
}
