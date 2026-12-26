//! What a company that no person runs does with its money each month (`0x00401c50`), and
//! when its creditors wind one up (`0x00428ad0`), as the original computes it
//! (`docs/evidence/rivals-v1.md`, #429).

use super::deals::BETWEEN_BANKRUPTCIES;
use super::{Finance, Line, Market, BOND, BOND_YEARS, MOST_BONDS};
use crate::money::Bars;

/// It borrows until its cash is above the first; above the second in a month it bought a
/// train in.
const OVERDRAWN: f64 = -250_000.0;
const OVERDRAWN_FOR_A_TRAIN: f64 = -30_000.0;
/// A new bond has to save so much interest a year to take an old one's place.
const WORTH_CHANGING: f64 = 8_000.0;
/// A bond of this rate and more is repaid early by a company that has nothing to build, and
/// by any other where the dearest is of the second.
const DEAR: f64 = 0.06;
const VERY_DEAR: f64 = 0.1;
/// What it keeps in cash beside the bond it repays, and what it repays one from at most.
const KEPT: f64 = 15_000.0;
const MOST_NEEDED: f64 = 550_000.0;
/// It buys back shares from this cash on, times what its chairman makes of it.
const RICH: f64 = 800_000.0;
/// It goes bankrupt with less cash than this and no year of the last three above the loss.
const BROKE: f64 = -300_000.0;
const LOSS: f64 = -20_000.0;
/// It issues stock at this price and more, for this much and more.
const LEAST_PRICE: f64 = 22.0;
const LEAST_ISSUE: f64 = 55_000.0;
const MOST_ISSUE: f64 = 800_000.0;
/// For the rate of its dearest bond, how high its shares have to stand over its book value
/// for stock to take the bond's place.
const STOCK_FOR_BONDS: [(f64, f64); 8] = [
    (0.07, 1.3),
    (0.08, 1.2),
    (0.09, 1.1),
    (0.10, 0.95),
    (0.11, 0.8),
    (0.12, 0.62),
    (0.13, 0.5),
    (0.14, 0.35),
];
/// How many bad years in a row end a company nobody runs, and one with a chairman.
pub const YEARS_OF_LOSS: [usize; 2] = [3, 4];

/// Who has the shares, and what its chairman is like.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Holders {
    /// Shares that players hold.
    pub held: i64,
    /// Whether a chairman runs it.
    pub chaired: bool,
    /// What the chairman makes of the cash the company has to have to buy back shares: 1
    /// for nobody.
    pub patience: f64,
}

/// What a company did in a month.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Deeds {
    pub borrowed: usize,
    pub repaid: usize,
    pub bought_back: i64,
    pub issued: i64,
    pub bankrupt: bool,
}

impl Finance {
    /// The dearest bond's place in the list, the first of equals (`0x0042a0e0`).
    fn dearest_bond(&self) -> Option<usize> {
        let mut found: Option<usize> = None;
        for (index, bond) in self.bonds.iter().enumerate() {
            if found.is_none_or(|best| self.bonds[best].rate < bond.rate) {
                found = Some(index);
            }
        }
        found
    }

    /// How many bonds new ones would take the place of to save most (`0x00401ec2`).
    fn bonds_to_change(&self, market: &Market) -> usize {
        let (mut best, mut most) = (0, 0.0);
        for count in 1..=self.bonds.len() {
            let mut tried = self.clone();
            let mut saved = -WORTH_CHANGING * count as f64;
            for _ in 0..count {
                let dearest = tried.dearest_bond().expect("it has as many");
                let bond = tried.bonds[dearest];
                saved += f64::from(bond.principal) * f64::from(bond.rate);
                tried.repay_bond(dearest, true);
            }
            for _ in 0..count {
                tried.issue_bond(market, BOND, BOND_YEARS);
                let bond = tried.bonds.last().expect("just issued");
                saved -= f64::from(bond.principal) * f64::from(bond.rate);
            }
            if saved > most {
                (best, most) = (count, saved);
            }
        }
        best
    }

    /// What a company that no person runs does with its money as a month begins. `bought`
    /// says that it bought a train in it, and `idle` that it has nothing to build: only then
    /// it buys back shares and repays a bond that is not very dear.
    pub fn rivals_month(
        &mut self,
        market: &Market,
        bars: &Bars,
        holders: Holders,
        (bought, idle): (bool, bool),
    ) -> Deeds {
        let mut deeds = Deeds::default();
        if !bars.bankruptcy && self.gives_up(market) {
            self.declare_bankruptcy(market);
            deeds.bankrupt = true;
            return deeds;
        }
        let mut change = match bars.bonds {
            true => 0,
            false => self.bonds_to_change(market),
        };
        for _ in 0..change {
            let dearest = self.dearest_bond().expect("it was counted");
            self.repay_bond(dearest, true);
            deeds.repaid += 1;
        }
        while !bars.bonds
            && (self.cash() < OVERDRAWN
                || (bought && self.cash() < OVERDRAWN_FOR_A_TRAIN)
                || change > 0)
            && self.bonds.len() < MOST_BONDS
        {
            // The original looks at no rating here: it pays for a bad one.
            self.issue_bond(market, BOND, BOND_YEARS);
            deeds.borrowed += 1;
            change = change.saturating_sub(1);
        }
        self.repay_dear_bonds(bars, idle, &mut deeds);
        if idle {
            self.buy_back_shares(market, bars, holders, &mut deeds);
        }
        if deeds == Deeds::default() {
            if !bars.bankruptcy && self.is_broke(market) {
                self.declare_bankruptcy(market);
                deeds.bankrupt = true;
            } else if !bars.bonds && !bars.stock {
                self.issue_stock_for_bonds(market, &mut deeds);
            }
        }
        if !bars.dividend && market.month == 12 {
            self.set_rivals_dividend(market, holders);
        }
        deeds
    }

    /// Where there is nothing to build, a bond of 6 % and more goes once the cash does for
    /// it and a little more. Else the dearest has to be of 10 %.
    fn repay_dear_bonds(&mut self, bars: &Bars, idle: bool, deeds: &mut Deeds) {
        let Some(first) = self.dearest_bond().filter(|_| !bars.bonds) else {
            return;
        };
        let bond = self.bonds[first];
        if !idle && f64::from(bond.rate) < VERY_DEAR {
            return;
        }
        let needed = (f64::from(bond.principal) + KEPT).min(MOST_NEEDED);
        while self.cash() > needed {
            let Some(dearest) = self.dearest_bond() else {
                return;
            };
            if f64::from(self.bonds[dearest].rate) < DEAR {
                return;
            }
            self.repay_bond(dearest, true);
            deeds.repaid += 1;
        }
    }

    fn buy_back_shares(
        &mut self,
        market: &Market,
        bars: &Bars,
        holders: Holders,
        deeds: &mut Deeds,
    ) {
        const LOT: i64 = 1_000;
        if bars.stock {
            return;
        }
        loop {
            let price = self.price_after(market, 0) as f64;
            let public = i64::from(self.shares) - holders.held;
            if self.cash() <= RICH * holders.patience
                || self.cash() <= price * holders.patience * LOT as f64 * 1.2
                || public < LOT
                // The original would go on to the last share.
                || i64::from(self.shares) <= LOT
            {
                return;
            }
            self.buy_back(market, LOT);
            deeds.bought_back += LOT;
        }
    }

    /// Whether it is so deep in debt after years of loss that it goes bankrupt in December.
    fn gives_up(&self, market: &Market) -> bool {
        let now = i32::from(market.year);
        let age = now - i32::from(self.founded_year);
        if market.month != 12 || now - self.bankruptcy_year < 13 || age < 4 {
            return false;
        }
        let years = || (0..3).map(|ago| self.profit(ago).unwrap_or(0.0));
        let lost = years().filter(|profit| *profit < -10_000.0).count();
        let revenue = (0..3).map(|ago| self.revenue(ago).unwrap_or(0.0));
        let most = match revenue.fold(0.0, f64::max) {
            revenue if revenue < 120_000.0 => -600_000.0,
            revenue if revenue < 230_000.0 => -1_100_000.0,
            revenue if revenue < 340_000.0 => -1_600_000.0,
            _ => -2_000_000.0,
        };
        let price = self.price_after(market, 0) as f64;
        self.cash() - self.debt() < most
            && price <= if lost == 3 { 20.0 } else { 15.0 }
            && self.line_lifetime(Line::Interest) <= most * 0.08
            && lost >= 2
            && years().sum::<f64>() <= -60_000.0
    }

    /// Whether it has no cash left and lost in each of the last years.
    fn is_broke(&self, market: &Market) -> bool {
        let now = i32::from(market.year);
        let age = now - i32::from(self.founded_year);
        let bad = |ago: usize| self.profit(ago).unwrap_or(0.0) <= LOSS;
        self.cash() < BROKE
            && age >= 3
            && (1..=3).all(bad)
            && now - self.bankruptcy_year >= BETWEEN_BANKRUPTCIES
    }

    /// Two lots of stock where the shares stand high enough for the rate of the dearest of
    /// several bonds. The bond is repaid from it the month after.
    fn issue_stock_for_bonds(&mut self, market: &Market, deeds: &mut Deeds) {
        let age = i32::from(market.year) - i32::from(self.founded_year);
        let Some(dearest) = self.dearest_bond().filter(|_| self.bonds.len() > 1) else {
            return;
        };
        if age < 1 {
            return;
        }
        let bond = self.bonds[dearest];
        let price = self.price_after(market, 0) as f64;
        let mut shares = (i64::from(self.shares) / 10_000 * 1_000).max(2_000);
        while shares as f64 * price > MOST_ISSUE && shares > 2_000 {
            shares -= 1_000;
        }
        let price = self.issue_price(market, shares) as f64;
        let worth = self.book_value_per_share(0).unwrap_or(0.0).max(1.0);
        let (rate, height) = (f64::from(bond.rate) + 0.001, price / worth);
        let late = |at: i32| market.minutes - at < super::YEAR_MINUTES;
        let pays = STOCK_FOR_BONDS
            .iter()
            .any(|(least, high)| rate >= *least && height >= *high);
        if price < LEAST_PRICE
            || shares as f64 * price < LEAST_ISSUE
            || self.cash() >= f64::from(bond.principal) + 5_000.0
            || self.issued[0].is_some_and(late)
            || !pays
        {
            return;
        }
        for _ in 0..2 {
            self.issue_shares(market, shares / 2);
            deeds.issued += shares / 2;
        }
    }

    /// The dividend of the next year, by the profits of three: a sixth of their mean, or a
    /// third of it and of the cash where the players have nearly every share.
    fn set_rivals_dividend(&mut self, market: &Market, holders: Holders) {
        if i32::from(market.year) - i32::from(self.founded_year) < 2 {
            return;
        }
        let profit = |ago: usize| self.profit(ago).unwrap_or(0.0);
        let mean = (profit(0) * 3.0 + profit(1) * 2.0 + profit(2)) / 6.0;
        let shares = f64::from(self.shares.max(1));
        let share = if i64::from(self.shares) - holders.held <= 1_000 {
            (mean + self.cash().max(0.0)) / 3.0 / shares
        } else {
            mean / 6.0 / shares
        };
        self.dividend_rate = if share < 0.1 {
            0.0
        } else {
            let rate = (f64::from(self.dividend_rate) + share + 0.1) / 2.0;
            ((rate * 10.0) as i32) as f32 / 10.0
        };
        self.dividend_rate = self.dividend_rate.min(self.most_dividend(market));
    }

    /// How many years in a row, the running one the first, the company has done so badly
    /// that its creditors could wind it up: a share under $5, $7 the year before and so on,
    /// a loss of more than $10,000, and less cash and book value than nothing. For one with
    /// a chairman $280,000 and $500,000 count as nothing. It ends after
    /// [`YEARS_OF_LOSS`].
    pub fn failing_years(&self, chaired: bool, year: u16) -> usize {
        let years = YEARS_OF_LOSS[usize::from(chaired)];
        let (cash, book) = match chaired {
            true => (280_000.0, 500_000.0),
            false => (0.0, 0.0),
        };
        let age = i32::from(year) - i32::from(self.founded_year);
        let bad = |ago: &usize| {
            let price = self.past_share_price(*ago);
            *ago as i32 <= age
                && price < 5.0 + 2.0 * *ago as f64
                && self.book_value(*ago).unwrap_or(0.0) < book
                && self.profit(*ago).unwrap_or(0.0) < -10_000.0
                && self.line(Line::Cash, *ago).unwrap_or(0.0) < cash
        };
        (0..years).take_while(bad).count()
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Founding, MONTH_MINUTES};
    use super::*;

    fn market(year: u16, month: u8) -> Market {
        Market {
            year,
            month,
            day: 1,
            minutes: (i32::from(year) * 12 + i32::from(month) - 1) * MONTH_MINUTES,
            economy: 2,
            prime_rate: Market::prime_in(2),
            share_price_factor: 1.0,
            credit_effect: 0,
            prime_effect: 0,
        }
    }

    /// A company of 1880 with $1,100,000 and 20,000 shares.
    fn company() -> Finance {
        let minutes = 1880 * 12 * MONTH_MINUTES;
        Finance::founded(2, 1880, minutes, &Founding::of(100_000))
    }

    const NOBODY: Holders = Holders {
        held: 0,
        chaired: false,
        patience: 1.0,
    };

    fn with_cash(cash: f64) -> Finance {
        let mut books = company();
        books.set_balance(Line::Cash, cash);
        books
    }

    #[test]
    fn it_borrows_what_it_is_overdrawn_and_more_easily_for_a_train() {
        let bars = Bars::default();
        let month = |cash: f64, bought: bool| {
            let mut books = with_cash(cash);
            books.set_balance(Line::Track, 2_000_000.0);
            let deeds = books.rivals_month(&market(1881, 3), &bars, NOBODY, (bought, true));
            (deeds.borrowed, books.cash())
        };
        assert_eq!(month(-20_000.0, true).0, 0);
        assert_eq!(month(-100_000.0, false).0, 0);
        // A bond brings $490,000.
        assert_eq!(month(-100_000.0, true), (1, 390_000.0));
        assert_eq!(month(-800_000.0, false), (2, 180_000.0));
        // Where bonds are barred it has none.
        let mut books = with_cash(-800_000.0);
        let no = Bars {
            bonds: true,
            ..Bars::default()
        };
        let deeds = books.rivals_month(&market(1881, 3), &no, NOBODY, (true, true));
        assert_eq!(deeds, Deeds::default());
    }

    /// An exchange pays the old bond first, and the rate of the new one is asked without it
    /// (`0x00401f2c`, then `0x00401f4c`).
    #[test]
    fn a_new_bonds_rate_is_asked_when_the_old_one_is_gone() {
        let now = market(1881, 3);
        let mut books = with_cash(30_000.0);
        books.set_balance(Line::Track, 800_000.0);
        books.issue_bond(&now, BOND, BOND_YEARS);
        books.bonds[0].rate = 0.3;
        let before = books.bond_rate(&now, BOND);
        let mut repaid = books.clone();
        repaid.repay_bond(0, true);
        let after = repaid.bond_rate(&now, BOND);
        assert!(after < before, "{after} {before}");
        let deeds = books.rivals_month(&now, &Bars::default(), NOBODY, (false, false));
        assert_eq!((deeds.repaid, deeds.borrowed), (1, 1));
        assert_eq!(books.bonds[0].rate, after);
    }

    #[test]
    fn it_repays_bonds_and_then_buys_back_shares() {
        let now = market(1881, 3);
        let mut books = with_cash(100_000.0);
        books.issue_bond(&now, BOND, BOND_YEARS);
        // $590,000: more than the bond and $15,000.
        let deeds = books.rivals_month(&now, &Bars::default(), NOBODY, (false, true));
        assert_eq!((deeds.repaid, books.bonds.len()), (1, 0));
        assert_eq!(books.cash(), 80_000.0);
        let mut books = with_cash(1_100_000.0);
        let deeds = books.rivals_month(&now, &Bars::default(), NOBODY, (false, true));
        assert!(deeds.bought_back >= 1_000);
        assert!(books.cash() < RICH && books.cash() > RICH - 100_000.0);
        // One that would build keeps its shares, and a bond that is not very dear.
        let kept =
            with_cash(1_100_000.0).rivals_month(&now, &Bars::default(), NOBODY, (false, false));
        assert_eq!(kept, Deeds::default());
        // A patient chairman waits for more.
        let patient = Holders {
            patience: 1.25,
            ..NOBODY
        };
        let kept =
            with_cash(990_000.0).rivals_month(&now, &Bars::default(), patient, (false, true));
        assert_eq!(kept.bought_back, 0);
        // Nobody sells what the players hold.
        let held = Holders {
            held: 20_000,
            ..NOBODY
        };
        let none = with_cash(5e6).rivals_month(&now, &Bars::default(), held, (false, true));
        assert_eq!(none.bought_back, 0);
    }

    /// The four companies founded in a game of the original, *Germantown*: what their first
    /// line and two trains left them of what the shares brought, the bonds they took in that
    /// month and the cash they had then, from saves.
    #[test]
    fn a_founder_borrows_until_the_account_is_nearly_even() {
        let now = market(1850, 4);
        for (left, bonds, cash) in [
            (-142_142.0, 1, 347_858.0),
            (-334_843.0, 1, 155_157.0),
            (-226_401.0, 1, 263_599.0),
            (-578_746.0, 2, 401_254.0),
            // $30,000 are nearly even, and a dollar more is not.
            (-30_000.0, 0, -30_000.0),
            (-30_001.0, 1, 459_999.0),
        ] {
            let mut books = with_cash(left);
            books.bonds.clear();
            let deeds = books.rivals_month(&now, &Bars::default(), NOBODY, (true, false));
            assert_eq!(
                (deeds.borrowed, books.bonds.len()),
                (bonds, bonds),
                "{left}"
            );
            assert!(
                (books.cash() - cash).abs() < 1.0,
                "{left}: {}",
                books.cash()
            );
        }
    }

    #[test]
    fn a_company_without_cash_and_profit_goes_bankrupt() {
        let mut books = with_cash(-310_000.0);
        for sum in &mut books.ledger[Line::Overhead as usize][0..=3] {
            *sum = -30_000.0;
        }
        books.set_balance(Line::Bonds, 0.0);
        let no_bonds = Bars {
            bonds: true,
            ..Bars::default()
        };
        assert!(!books.is_broke(&market(1882, 3)), "it is too young");
        let deeds = books.rivals_month(&market(1884, 3), &no_bonds, NOBODY, (false, true));
        assert!(deeds.bankrupt);
        assert_eq!(books.bankruptcy_year, 1884);
        assert!(books.cash() > -310_000.0);
        // Not twice in five years.
        books.set_balance(Line::Cash, -900_000.0);
        assert!(!books.is_broke(&market(1888, 3)));
        assert!(books.is_broke(&market(1889, 3)));
    }

    #[test]
    fn a_dividend_follows_the_profits_of_three_years() {
        let mut books = with_cash(500_000.0);
        for (ago, profit) in [300_000.0, 200_000.0, 100_000.0].into_iter().enumerate() {
            books.ledger[Line::FreightRevenue as usize][ago] = profit;
        }
        books.set_rivals_dividend(&market(1881, 12), NOBODY);
        assert_eq!(books.dividend_rate, 0.5, "too young to think of it");
        books.ledger[super::super::deals::LINE_SHARE_PRICE][1] = 60.0;
        // A sixth of $233,333 on 20,000 shares is $1.94; half way there from $0.50.
        books.set_rivals_dividend(&market(1884, 12), NOBODY);
        assert_eq!(books.dividend_rate, 1.2);
        books.ledger[Line::FreightRevenue as usize][0] = -500_000.0;
        books.set_rivals_dividend(&market(1885, 12), NOBODY);
        assert_eq!(books.dividend_rate, 0.0);
    }

    #[test]
    fn bad_years_in_a_row_end_a_company() {
        let mut books = company();
        books.share_price = 4.0;
        for ago in 0..4 {
            books.ledger[super::super::deals::LINE_SHARE_PRICE][ago] = 4.0;
            books.ledger[Line::Overhead as usize][ago] = -50_000.0;
            books.ledger[Line::Cash as usize][ago] = -100_000.0;
        }
        assert_eq!(books.failing_years(false, 1884), 3);
        assert_eq!(books.failing_years(true, 1884), 4);
        // Only as old as it is.
        assert_eq!(books.failing_years(false, 1881), 2);
        // One year with some cash breaks the row for a company nobody runs.
        books.ledger[Line::Cash as usize][1] = 100_000.0;
        assert_eq!(books.failing_years(false, 1884), 1);
        assert_eq!(books.failing_years(true, 1884), 4);
        books.share_price = 5.0;
        assert_eq!(books.failing_years(true, 1884), 0);
    }
}
