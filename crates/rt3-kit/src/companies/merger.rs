//! Shares of other companies, the vote on a merger and what follows for the books, and how
//! shareholders dismiss a chairman, as the original computes them
//! (`docs/evidence/mergers-v1.md`, #433).

use super::deals::{LINE_DIVIDENDS_PAID, LINE_PERFORMANCE, LINE_SHARE_PRICE};
use super::{Bond, Finance, Market, LINE_EARNINGS_PER_SHARE};
use super::{MOST_BONDS, YEARS_OF_LOSS};

/// What the track and the stations of a company that was wound up cost, of what they stand
/// at in its books (`0x00424200`).
pub const SALVAGE: f64 = 0.66666;
/// How a year has to have gone at best for the shareholders to hold it against the
/// chairman: the year that ends, the one before and the one before that (`0x00428ad0`).
const DISGRACE: [i32; 3] = [-15, -10, -5];
/// How many such years in a row bring a warning, and then the end.
const YEARS_OF_DISGRACE: usize = 2;
/// A chairman of the company that is bought votes with this much less favour
/// (`0x004ebd10`), and every player with a little less than the public.
const OWN_COMPANY: f64 = 0.45;
const A_PLAYER: f64 = 0.1;

/// What the public thinks of an offer to merge, before chance: 0 or less for nobody and 1 or
/// more for all.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mood(pub f64);

impl Mood {
    /// With what chance makes of it: `draw` is a whole number from -10 to 10.
    pub fn drawn(self, draw: i32) -> Mood {
        Mood(self.0 + f64::from(draw) / 100.0)
    }

    /// How many of the public's shares are for it, in whole thousands.
    pub fn votes_of(self, public: i64) -> i64 {
        (public.max(0) as f64 * self.0.clamp(0.0, 1.0)) as i64 / 1_000 * 1_000
    }

    /// What the public thinks of making somebody chairman of a company (`0x0050c940`): by how
    /// its chairman did, and how they did in the chair they have.
    pub fn for_a_chair(theirs: i32, own: i32) -> Mood {
        Mood(0.2 - f64::from(theirs) / 60.0 + f64::from(own) / 80.0)
    }

    /// Whether a player no person plays, and who does not run the company, is for a new
    /// chairman. The draws are from -20 to 20 and from 0 to 100.
    pub fn chooses(self, draws: [i32; 2]) -> bool {
        let favour = self.0.clamp(0.0, 1.0) + f64::from(draws[0]) / 100.0;
        favour * 100.0 > f64::from(draws[1])
    }

    /// Whether a player no person plays is for it. `runs` says that it is their own company
    /// that is bought; the draws are from -20 to 20 and from 0 to 100.
    pub fn persuades(self, runs: bool, draws: [i32; 2]) -> bool {
        let own = if runs { OWN_COMPANY } else { 0.0 };
        let favour = self.0 - A_PLAYER - own + f64::from(draws[0]) / 100.0;
        favour * 100.0 > f64::from(draws[1])
    }
}

/// Whether so many of all shares carry a vote: more than half.
pub fn carries(votes: i64, shares: i64) -> bool {
    votes > shares / 2
}

/// How the shareholders of a company stand to its chairman as a year ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confidence {
    Kept,
    /// Enough votes are against the chairman.
    Lost,
}

impl Finance {
    /// What its shares earned those who had them, by the year: the rise of the price and
    /// the dividends of five years, the last ones first (`0x004246b0`).
    pub fn mean_return(&self, market: &Market) -> f64 {
        if !self.active {
            return 0.0;
        }
        let price = self.computed_share_price(market).unwrap_or(0.0);
        let paid = f64::from(self.dividends_paid);
        self.return_by(market.month, price, paid, i32::from(market.year))
    }

    /// The same by the price and the dividends of the running year.
    pub(super) fn return_by(&self, month: u8, last: f64, paid: f64, now: i32) -> f64 {
        const LEAST: f64 = 0.0001;
        let founded = i32::from(self.founded_year);
        let of = |line: usize, ago: usize| self.ledger[line].get(ago).copied().unwrap_or(0.0);
        let price = |ago: usize| match ago {
            0 => last,
            _ => of(LINE_SHARE_PRICE, ago),
        };
        let (mut sum, mut weights) = (0.0, 0.0);
        for ago in 0..5_usize {
            let year = now - ago as i32;
            if year < founded {
                continue;
            }
            let before = match year - 1 < founded {
                true => f64::from(self.first_share_price),
                false => price(ago + 1),
            };
            let paid = match ago {
                0 => paid,
                _ => of(LINE_DIVIDENDS_PAID, ago),
            };
            let gain = match before > 0.0 {
                true => (paid + price(ago) - before) / before.max(LEAST),
                false => 1.0,
            };
            // Of the running year only so much counts as is gone, and its gain by the year.
            let (weight, gone) = match ago {
                0 => (5.0, f64::from(month) / 12.0),
                _ => ((5 - ago) as f64, 1.0),
            };
            weights += weight * gone;
            sum += weight * gain;
        }
        sum / weights.max(LEAST)
    }

    /// How the public takes an offer of so much a share of this company, by what is offered
    /// over the price and by what the shares of the company that offers it earned. An event
    /// of the map can make it want more: `premium` is 1 without one.
    pub fn mood_for(&self, market: &Market, offer: i64, premium: f64, buyers_return: f64) -> Mood {
        let price = self.computed_share_price(market).unwrap_or(0.0);
        let worth = self.fundamental_share_price(market).unwrap_or(0.0);
        let usual = ((price + worth) / 2.0).max(1.0);
        let over = offer as f64 / usual - 1.0;
        Mood(over / premium.max(0.01) * 0.7 + 0.1 + (buyers_return - 0.1) / 3.0)
    }

    /// Takes over the bonds of another company. A company has twenty at most: what is more
    /// goes into the last one, which then has the mean rate and the mean year of all in it
    /// (`0x00427e20`).
    pub fn take_bonds(&mut self, bonds: &[Bond]) {
        let mut more: Vec<Bond> = Vec::new();
        for bond in bonds {
            match self.bonds.len() < MOST_BONDS {
                true => self.bonds.push(*bond),
                false => more.push(*bond),
            }
        }
        let Some(last) = self.bonds.last_mut().filter(|_| !more.is_empty()) else {
            return;
        };
        more.push(*last);
        let mean = |of: &dyn Fn(&Bond) -> f64| -> f64 {
            let all: f64 = more.iter().map(|one| f64::from(one.principal)).sum();
            let sum: f64 = more
                .iter()
                .map(|one| f64::from(one.principal) * of(one))
                .sum();
            sum / all.max(1.0)
        };
        *last = Bond {
            principal: more.iter().map(|one| one.principal).sum(),
            due_year: (mean(&|one| f64::from(one.due_year)) + 0.1) as i32,
            rate: mean(&|one| f64::from(one.rate)) as f32,
        };
    }

    /// Whether the shareholders are against the chairman as a year ends (`0x00428ad0`): the
    /// public has more than half of all shares, the chairman did badly for two years in a
    /// row at least with less than a dollar earned a share, and more than half of the votes
    /// are against them. `since` is the year they took the chair, and `players` the shares
    /// that players no person plays hold, but the chairman's. The year has been judged.
    pub fn confidence(&self, year: u16, since: i32, public: i64, players: i64) -> Confidence {
        let shares = i64::from(self.shares);
        if public <= shares / 2 {
            return Confidence::Kept;
        }
        let of = |line: usize, ago: usize| self.ledger[line].get(ago).copied().unwrap_or(0.0);
        let first = i32::from(self.founded_year).max(since);
        let bad = |(ago, most): &(usize, i32)| {
            i32::from(year) - *ago as i32 >= first
                && of(LINE_PERFORMANCE, *ago) < f64::from(*most)
                && of(LINE_EARNINGS_PER_SHARE, *ago) < 1.0
        };
        let years = DISGRACE.into_iter().enumerate().take_while(bad).count();
        if years < YEARS_OF_DISGRACE {
            return Confidence::Kept;
        }
        let against = (f64::from(-self.performance) * 1.75).min(100.0);
        let mut votes = (public as f64 * against / 100.0) as i64;
        if against > 50.0 {
            votes += players;
        }
        match votes as f64 > shares as f64 * 0.5 {
            true => Confidence::Lost,
            false => Confidence::Kept,
        }
    }

    /// What the shareholders think of its chairman, who leaves the chair in a year
    /// (`0x00476900`): the less, the shorter they had it, down to ten years.
    pub fn standing_of_who_leaves(&self, year: i32) -> i32 {
        const YEARS: i32 = 10;
        const A_YEAR: i32 = 7;
        const LEAST: i32 = -99;
        let years = (year - i32::from(self.chaired_since)).clamp(0, YEARS);
        (self.performance + (years - YEARS) * A_YEAR).max(LEAST)
    }

    /// Gives it a chairman of whom the shareholders think so much, or none by the number 0
    /// (`0x00427c70`).
    pub fn new_chairman(&mut self, player: i32, standing: i32, year: i32) {
        self.chairman = player;
        self.performance = standing;
        self.chairman_salary = super::FOUNDERS_SALARY;
        self.chaired_since = year.clamp(0, i32::from(u16::MAX)) as u16;
    }

    /// How many bad years in a row bring the player's company the creditors' warning, and
    /// how many their end of it: theirs counts as one nobody runs.
    pub const fn years_before_creditors() -> [usize; 2] {
        let last = YEARS_OF_LOSS[0];
        [last - 1, last]
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Founding, MONTH_MINUTES};
    use super::*;

    /// 27 votes for a chair in the running original (2026-12-28), as thousands of shares: how
    /// the chairman and the player did, what the public held, and how much of it was for the
    /// player each time.
    #[test]
    fn the_public_votes_on_a_chairman_as_in_the_original() {
        type Votes<'a> = ((i32, i32), i64, &'a [i64]);
        let seen: [Votes; 8] = [
            ((21, 40), 32, &[9, 10, 13]),
            ((21, 40), 28, &[8, 11, 11, 12]),
            ((21, 40), 21, &[7, 8, 8, 9]),
            ((35, 40), 16, &[0, 2, 2, 3]),
            ((35, 40), 14, &[0, 1, 2]),
            ((35, 40), 10, &[1, 1, 2]),
            ((4, -33), 19, &[0, 0, 0]),
            ((4, -33), 12, &[0, 0, 0]),
        ];
        for ((theirs, own), public, votes) in seen {
            let mood = Mood::for_a_chair(theirs, own);
            let could: Vec<i64> = (-10..=10)
                .map(|draw| mood.drawn(draw).votes_of(public * 1_000) / 1_000)
                .collect();
            for vote in votes {
                assert!(could.contains(vote), "{vote} of {public}: {could:?}");
            }
        }
        // A tie is lost.
        assert!(!carries(20_000, 40_000) && carries(21_000, 40_000));
    }

    #[test]
    fn who_leaves_a_chair_soon_is_thought_less_of() {
        let mut books = Finance::founded(1, 1_850, 0, &Founding::of(100_000));
        books.performance = 40;
        let after = [1_850, 1_855, 1_860, 1_890].map(|year| books.standing_of_who_leaves(year));
        assert_eq!(after, [-30, 5, 40, 40]);
        books.performance = -60;
        assert_eq!(books.standing_of_who_leaves(1_850), -99);
        books.new_chairman(1, 5, 1_855);
        assert_eq!((books.performance, books.chairman_salary), (5, 10_000));
        assert_eq!(books.standing_of_who_leaves(1_856), 5 - 63);
    }

    fn market(year: u16, month: u8) -> Market {
        Market {
            year,
            month,
            day: 28,
            minutes: (i32::from(year) * 12 + i32::from(month) - 1) * MONTH_MINUTES,
            economy: 2,
            prime_rate: 0.07,
            share_price_factor: 1.0,
            credit_effect: 0,
            prime_effect: 0,
        }
    }

    fn company() -> Finance {
        Finance::founded(1, 1850, 1850 * 12 * MONTH_MINUTES, &Founding::of(100_000))
    }

    #[test]
    fn the_public_goes_by_what_is_offered_over_the_price() {
        let books = company();
        let now = market(1850, 1);
        assert_eq!(books.computed_share_price(&now), Some(55.0));
        assert_eq!(books.fundamental_share_price(&now), Some(55.0));
        // The price alone brings a tenth of the public, twice the price eight tenths. A
        // buyer whose shares earned 10 % a year is neither liked nor disliked.
        let mood = |offer, premium, earned| books.mood_for(&now, offer, premium, earned).0;
        assert!((mood(55, 1.0, 0.1) - 0.1).abs() < 1e-9);
        assert!((mood(110, 1.0, 0.1) - 0.8).abs() < 1e-9);
        assert!((mood(110, 2.0, 0.1) - 0.45).abs() < 1e-9);
        assert!((mood(110, 1.0, -0.2) - 0.7).abs() < 1e-9);
        assert_eq!(Mood(0.45).votes_of(18_000), 8_000);
        assert_eq!(
            (Mood(1.4).votes_of(18_500), Mood(-0.2).votes_of(18_000)),
            (18_000, 0)
        );
        assert!(Mood(0.8).persuades(false, [0, 69]) && !Mood(0.8).persuades(false, [0, 71]));
        assert!(Mood(0.8).persuades(true, [0, 24]) && !Mood(0.8).persuades(true, [-20, 6]));
        assert!(!carries(10_000, 20_000) && carries(10_001, 20_000));
    }

    #[test]
    fn a_share_earns_by_its_price_and_its_dividends() {
        let mut books = company();
        // Of $55 at the founding nothing is gained in the first month.
        assert_eq!(books.mean_return(&market(1850, 1)), 0.0);
        books.dividends_paid = 5.5;
        // A tenth in half a year is a fifth in a whole one.
        let half = books.mean_return(&market(1850, 6));
        assert!((half - 0.2).abs() < 1e-6, "{half}");
        books.ledger[LINE_SHARE_PRICE][1] = 60.0;
        books.ledger[LINE_DIVIDENDS_PAID][1] = 0.5;
        books.dividends_paid = 0.0;
        let now = market(1851, 12);
        let price = books.computed_share_price(&now).unwrap();
        let wanted = (5.0 * (price - 60.0) / 60.0 + 4.0 * 0.1) / 9.0;
        assert!((books.mean_return(&now) - wanted).abs() < 1e-9);
        books.active = false;
        assert_eq!(books.mean_return(&now), 0.0);
    }

    #[test]
    fn the_twentieth_bond_takes_what_is_too_much() {
        let bond = |principal, due_year, rate| Bond {
            principal,
            due_year,
            rate,
        };
        let mut books = company();
        books.bonds = vec![bond(500_000, 1880, 0.08); 18];
        books.take_bonds(&[bond(500_000, 1870, 0.10)]);
        assert_eq!((books.bonds.len(), books.bonds[18].due_year), (19, 1870));
        books.take_bonds(&[
            bond(500_000, 1880, 0.08),
            bond(500_000, 1890, 0.10),
            bond(1_000_000, 1900, 0.12),
        ]);
        assert_eq!(books.bonds.len(), 20);
        let last = books.bonds[19];
        assert_eq!((last.principal, last.due_year), (2_000_000, 1892));
        assert!((last.rate - 0.105).abs() < 1e-6);
    }

    #[test]
    fn shareholders_give_up_a_chairman_after_two_bad_years() {
        let mut books = company();
        books.shares = 100_000;
        let of = |books: &Finance, public, players| books.confidence(1855, 1850, public, players);
        books.performance = -40;
        books.ledger[LINE_PERFORMANCE][..3].copy_from_slice(&[-40.0, -30.0, 5.0]);
        // 70 % of 90,000 votes are against.
        assert_eq!(of(&books, 90_000, 0), Confidence::Lost);
        assert_eq!(
            of(&books, 50_000, 0),
            Confidence::Kept,
            "half is the players'"
        );
        // 42,000 of the public's 60,000 are not enough; other players' shares join them.
        assert_eq!(of(&books, 60_000, 0), Confidence::Kept);
        assert_eq!(of(&books, 60_000, 10_000), Confidence::Lost);
        // One bad year is forgiven, a dollar earned a share too, and years before the
        // chairman came do not count.
        assert_eq!(books.confidence(1855, 1855, 90_000, 0), Confidence::Kept);
        books.ledger[LINE_EARNINGS_PER_SHARE][1] = 1.0;
        assert_eq!(of(&books, 90_000, 0), Confidence::Kept);
        books.ledger[LINE_EARNINGS_PER_SHARE][1] = 0.0;
        books.ledger[LINE_PERFORMANCE][1] = -10.0;
        assert_eq!(of(&books, 90_000, 0), Confidence::Kept);
        assert_eq!(Finance::years_before_creditors(), [2, 3]);
    }
}
