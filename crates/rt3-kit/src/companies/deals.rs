//! What a company can do with bonds, shares and its dividend, what it is charged by
//! the month and what happens at a year's end, as the original computes it
//! (`docs/evidence/money-and-shares-v1.md`, #403).
//!
//! The formulas work on the record itself ([`Finance`]), so that they are the ones
//! that are held against maps and saves.

use super::{Bond, Finance, Line, Market, LEDGER_YEARS, LINES};

/// The one bond the original offers (`0x004c3890`): so much, for so many years.
pub const BOND: i32 = 500_000;
pub const BOND_YEARS: i32 = 30;
pub const MOST_BONDS: usize = 20;
/// No bond is issued under this rating, a *B*.
pub const LEAST_RATING: i32 = 5;
/// No stock is issued for less a share (`0x004c3f30`).
pub const LEAST_ISSUE_PRICE: i64 = 5;
/// The fees, of what changes hands. All are miscellaneous costs.
pub const BOND_FEE: f64 = 0.02;
pub const ISSUE_FEE: f64 = 0.05;
pub const BUY_BACK_FEE: f64 = 0.02;
/// The yearly salary and overhead a company starts with (`0x00428420`).
pub const FOUNDERS_SALARY: i32 = 10_000;
pub const OVERHEAD_AT_FIRST: i32 = 6_000;
/// The original's calendar has twelve months of 28 days.
pub const MONTH_MINUTES: i32 = 40_320;
pub const YEAR_MINUTES: i32 = 12 * MONTH_MINUTES;
/// Interest is counted on so much cash at most.
const MOST_CASH: f64 = 5e8;
/// Of an issue or a purchase, the part that has moved the price when it is quoted.
const QUOTED: f64 = 0.7;
/// How many years the original runs before a game (`0x00437b20`).
const YEARS_BEFORE_A_GAME: usize = 3;

pub(super) const LINE_SHARE_PRICE: usize = 28;
/// How long a bankruptcy keeps another away, in years.
pub(super) const BETWEEN_BANKRUPTCIES: i32 = 5;
const LINE_CREDIT_RATING: usize = 34;
pub(super) const LINE_DIVIDENDS_PAID: usize = 35;
pub(super) const LINE_PERFORMANCE: usize = 41;
const LINE_SALARY: usize = 42;

/// The most a founder puts in (`0x0047c070`).
const MOST_OWN: i64 = 100_000_000;
/// The least, as long as there is not a million.
const LEAST_OWN: i64 = 80_000;

/// The steps a sum of money goes by in the window.
fn step(sum: i64) -> i64 {
    match sum {
        ..100_000 => 1_000,
        100_000..1_000_000 => 10_000,
        1_000_000..10_000_000 => 100_000,
        10_000_000..100_000_000 => 1_000_000,
        _ => 10_000_000,
    }
}

/// The sums that a slider of the original's window for a new company offers: from the least by
/// steps to the most.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    pub least: i64,
    pub most: i64,
    pub step: i64,
}

impl Range {
    /// What a founder with so much money can put in themselves (`0x0047c070`).
    pub fn own(money: i64) -> Range {
        let money = money.clamp(0, MOST_OWN);
        let step = step(money.max(100_000));
        let most = money - money % step;
        let least = if money < 1_000_000 { LEAST_OWN } else { step };
        Range {
            least: least.min(most),
            most,
            step,
        }
    }

    /// What the public puts in where the founder puts in so much (`0x0047bea0`): ten dollars
    /// for one of a founder nobody knows yet.
    pub fn outside(own: i64) -> Range {
        Range::outside_for(own, 0)
    }

    /// The same for a founder of whom shareholders think so much, in percent (`0x00476950`).
    pub fn outside_for(own: i64, reputation: i32) -> Range {
        let for_one = (f64::from(100 + reputation) / 100.0 * 10.0).max(0.5) as f32;
        let most = ((own as f32 * for_one) as i64)
            .max(200_000 - own)
            .clamp(50_000, 4_000_000);
        let step = step(most);
        let least = (most / 2).min(500_000 - own).max(0);
        let least = (least + step - 1) / step * step;
        Range {
            least,
            most: (most - most % step).max(least + step),
            step,
        }
    }

    pub fn has(&self, sum: i64) -> bool {
        (self.least..=self.most).contains(&sum) && (sum - self.least) % self.step == 0
    }
}

/// What a new company is founded with (`0x0047bea0`, `0x00428420`, `0x0047d080`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Founding {
    /// What the founder and what the public put in, before rounding to whole shares.
    pub own: i64,
    pub outside: i64,
    pub shares: i64,
    /// The first price of a share, which can end in a half or a quarter; they are
    /// sold for whole dollars.
    pub first_price: f32,
    /// The founder's shares and what they were paid.
    pub founders: i64,
    pub paid: i64,
    /// The company's cash.
    pub cash: i64,
}

impl Founding {
    /// The company of a founder with so much money, who puts in all of it and takes
    /// all the public offers: what the original's window stands at when it opens.
    pub fn of(money: i64) -> Founding {
        let own = money.clamp(0, MOST_OWN);
        // Less than a hundred thousand goes by ten thousands too.
        let own = own - own % step(own.max(100_000));
        Founding::by_a_person(own, Range::outside(own).most)
    }

    /// The company of a founder with so much money who chooses, or `None` for what the
    /// original's window does not offer.
    pub fn chosen(money: i64, own: i64, outside: i64) -> Option<Founding> {
        Founding::chosen_by(money, 0, own, outside)
    }

    /// The same of a founder of whom shareholders think so much.
    pub fn chosen_by(money: i64, reputation: i32, own: i64, outside: i64) -> Option<Founding> {
        let offered = Range::outside_for(own, reputation).has(outside);
        let offered = offered && Range::own(money).has(own);
        offered.then(|| Founding::by_a_person(own, outside))
    }

    fn by_a_person(own: i64, outside: i64) -> Founding {
        Founding::with(own, outside, |price| (own / price + 500) / 1_000 * 1_000)
    }

    /// The company of a chairman no person plays (`0x004073a0`): all of their money, of what
    /// is over $3,000,000 a half, and from the public what is missing to $1,500,000, up to
    /// nine times as much as they put in.
    pub fn of_a_rival(money: i64) -> Founding {
        const ENOUGH: i64 = 3_000_000;
        const WANTED: i64 = 1_500_000;
        let own = money.clamp(0, 100_000_000);
        let own = own.min(ENOUGH) + (own - ENOUGH).max(0) / 2;
        let own = own / 1_000 * 1_000;
        let outside = (WANTED - own).max(0).min(own * 9);
        // What is a little short of a thousand shares more buys them on credit.
        Founding::with(own, outside, |price| {
            (money + 8_000) / price / 1_000 * 1_000
        })
    }

    /// The shares of a company with so much money, and how many of them its founder takes at
    /// a price.
    fn with(own: i64, outside: i64, takes: impl Fn(i64) -> i64) -> Founding {
        let sum = own + outside;
        let mut first_price = (sum / 10_000) as f32;
        while first_price >= 100.0 {
            first_price /= 2.0;
        }
        let shares = (sum as f32 / first_price / 1_000.0) as i64 * 1_000;
        let price = first_price as i64;
        let founders = takes(price.max(1)).clamp(0, shares);
        Founding {
            own,
            outside,
            shares,
            first_price,
            founders,
            paid: founders * price,
            cash: shares * price,
        }
    }
}

/// What became of the dividend as it was due.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Dividend {
    /// So much was paid, per share and in all.
    Paid { share: f64, all: f64 },
    /// It was more than the board bears: the new yearly rate, and what was paid.
    Cut { rate: f32, share: f64, all: f64 },
    /// The board stopped it.
    Suspended,
    /// None is set.
    None,
}

/// `base` to a power between 0 and 1, the same on every machine: the library's own
/// may differ in the last place from one to another.
pub(super) fn power(base: f64, exponent: f64) -> f64 {
    if base.is_nan() || base <= 0.0 {
        return 0.0;
    }
    let (mut mantissa, mut twos) = (base, 0.0);
    while mantissa > 1.5 {
        mantissa /= 2.0;
        twos += 1.0;
    }
    while mantissa < 0.75 {
        mantissa *= 2.0;
        twos -= 1.0;
    }
    // ln m = 2 (t + t³/3 + t⁵/5 + …) with t = (m - 1) / (m + 1).
    let t = (mantissa - 1.0) / (mantissa + 1.0);
    let (mut term, mut sum) = (t, 0.0);
    for odd in (1..60).step_by(2) {
        sum += term / f64::from(odd);
        term *= t * t;
    }
    let mut left = exponent * (2.0 * sum + twos * std::f64::consts::LN_2);
    let mut squared = 0;
    while left.abs() > 0.5 {
        left /= 2.0;
        squared += 1;
    }
    let (mut term, mut result) = (1.0, 1.0);
    for n in 1..24 {
        term *= left / f64::from(n);
        result += term;
    }
    for _ in 0..squared {
        result *= result;
    }
    result
}

/// More than once as much counts by its root, and no more than twice.
fn eased(gain: f64) -> f64 {
    let gain = if gain > 1.0 {
        gain.sqrt()
    } else if gain < -1.0 {
        -(-gain).sqrt()
    } else {
        gain
    };
    gain.clamp(-2.0, 2.0)
}

impl Market {
    /// The prime rate that companies are asked, with what events add
    /// (`0x00424580`).
    pub fn prime(&self) -> f64 {
        f64::from(self.prime_rate) + f64::from(self.prime_effect) / 100.0
    }

    /// The prime rate in a state of the economy (`0x004339b0`, `0x00433740`): 9 % in
    /// a depression to 5 % in a boom.
    pub fn prime_in(economy: usize) -> f32 {
        (9 - economy.min(4) as i32) as f32 / 100.0
    }
}

/// What cash earns by the year at a prime rate: four points less, and less for a
/// lot of it.
pub fn earned_on_cash(cash: f64, prime: f64) -> f64 {
    let rate = prime - 0.04;
    let most = match cash {
        cash if cash > 5e8 => 0.01,
        cash if cash > 2e7 => 0.02,
        cash if cash > 5e6 => 0.03,
        cash if cash > 2e6 => 0.04,
        _ => f64::INFINITY,
    };
    rate.min(most)
}

impl Finance {
    /// A company as it is founded, by the id it has. Its cash is the founding's.
    pub fn founded(id: u32, year: u16, minutes: i32, founding: &Founding) -> Finance {
        let mut finance = Finance {
            id,
            active: true,
            chairman: 1,
            founded_year: year,
            chaired_since: year,
            shares: founding.shares as i32,
            dividend_rate: 0.5,
            trade_pressure: 0.0,
            first_share_price: founding.first_price,
            share_price: founding.first_price,
            bonds: Vec::new(),
            chairman_salary: FOUNDERS_SALARY,
            yearly_overhead: OVERHEAD_AT_FIRST,
            bankruptcy_year: 0,
            founded_minutes: minutes,
            dividends_paid: 0.0,
            performance: 0,
            bonus_year: 0,
            mishaps_now: [0; 2],
            issued: [None; 2],
            ledger: vec![[0.0; LEDGER_YEARS]; LINES],
            lifetime: vec![0.0; LINES],
            loads: super::Counter::default(),
            express_loads: super::Counter::default(),
            freight_loads: super::Counter::default(),
            haste: Default::default(),
            cargo: Vec::new(),
            territories: Vec::new(),
            variables: [0; 4],
            share_price_effect: 0,
            track_left: None,
            warned_in: 0,
        };
        finance.set_balance(Line::Cash, founding.cash as f64);
        finance
    }

    /// The company of a map as a new game takes it over: its shares, its first price,
    /// its dividend and its cash. The original counts it as founded in the year the
    /// scenario starts (`0x004268e0`). What it has built is not taken over.
    pub fn taken_over(&self, year: u16, minutes: i32) -> Finance {
        let founding = Founding {
            own: 0,
            outside: 0,
            shares: i64::from(self.shares),
            first_price: self.first_share_price,
            founders: 0,
            paid: 0,
            cash: self.cash() as i64,
        };
        Finance {
            dividend_rate: self.dividend_rate,
            share_price: self.share_price,
            ..Finance::founded(self.id, year, minutes, &founding)
        }
    }

    /// The company of a map as a game that began before [`Finance::taken_over_turned`] took it
    /// over with its railway: its books as they stand on the map, with the finished years, what
    /// the board pays and the salary, the running year at nothing, and the map's year of
    /// founding if that is no later than the scenario's first.
    pub fn taken_over_running(&self, year: u16, minutes: i32) -> Finance {
        let mut finance = self.clone();
        for line in Line::ExpressRevenue as usize..=Line::MiscCosts as usize {
            finance.ledger[line][0] = 0.0;
            finance.lifetime[line] = 0.0;
        }
        finance.founded_year = self.founded_year.min(year);
        finance.founded_minutes = self.founded_minutes.min(minutes);
        finance.dividends_paid = 0.0;
        finance
    }

    /// The same as the original does it: it runs three years before the game and turns the
    /// books at the end of each. So what the map has of the running year stands three years
    /// back, with empty years since, and the company is founded as the game begins. Seen in
    /// its first saves of *Poland*, *Japan Trembles* and *Eastern Canada*.
    pub fn taken_over_turned(&self, year: u16, minutes: i32) -> Finance {
        let mut finance = self.clone();
        for _ in 0..YEARS_BEFORE_A_GAME {
            finance.turn_the_page();
        }
        finance.lifetime[Line::ExpressRevenue as usize..=Line::MiscCosts as usize].fill(0.0);
        (finance.founded_year, finance.founded_minutes) = (year, minutes);
        finance.dividends_paid = 0.0;
        finance
    }

    /// Writes an amount to a line of this year, as income or, below zero, as a cost.
    /// The cash is the caller's.
    pub fn note(&mut self, line: Line, amount: f64) {
        self.ledger[line as usize][0] += amount;
        self.lifetime[line as usize] += amount;
    }

    /// Writes an amount to a line and takes it from the cash or puts it there
    /// (`0x0042a080`).
    pub fn pay(&mut self, line: Line, amount: f64) {
        self.note(line, amount);
        self.note(Line::Cash, amount);
    }

    /// What a balance line stands at now.
    pub fn set_balance(&mut self, line: Line, value: f64) {
        self.ledger[line as usize][0] = value;
        self.lifetime[line as usize] = value;
    }

    /// All that came in since the founding, and all that it cost, as a positive sum.
    pub fn lifetime_sums(&self) -> [f64; 2] {
        let sum =
            |lines: &[Line]| -> f64 { lines.iter().map(|line| self.line_lifetime(*line)).sum() };
        let costs = sum(&Line::OPERATING) + self.line_lifetime(Line::Interest);
        [sum(&Line::REVENUE), -costs]
    }

    /// The ledger as text for a digest: every line that is not empty.
    pub fn canonical_ledger(&self) -> String {
        use std::fmt::Write;
        let mut out = String::new();
        for (line, years) in self.ledger.iter().enumerate() {
            let ever = self.lifetime[line];
            if ever == 0.0 && years.iter().all(|value| *value == 0.0) {
                continue;
            }
            write!(out, "ledger {line} {:016x}", ever.to_bits()).unwrap();
            for value in years {
                write!(out, " {:016x}", value.to_bits()).unwrap();
            }
            out.push('\n');
        }
        out
    }

    // ---- bonds -----------------------------------------------------------

    /// The mean yearly rate of the bonds, by their size (`0x00423e40`).
    pub fn mean_bond_rate(&self) -> f64 {
        let all: f64 = self.bonds.iter().map(|b| f64::from(b.principal)).sum();
        if all == 0.0 {
            return 0.0;
        }
        let interest = |bond: &Bond| f64::from(bond.principal) * f64::from(bond.rate);
        self.bonds.iter().map(interest).sum::<f64>() / all
    }

    /// The credit rating from 0 to 10 (`0x00425320`), with `more` dollars borrowed
    /// besides: how well the earnings of four years cover the interest, and what part
    /// of all there is is owed, times the state of the economy; and less for a small
    /// or a young company and after a bankruptcy.
    ///
    /// The original takes `more` off the debt where it works out the interest, and
    /// adds it where it works out the share that is owed. That is kept.
    pub fn credit_rating(&self, market: &Market, more: i32) -> i32 {
        if !self.active {
            return 0;
        }
        let now = i32::from(market.year);
        let founded = i32::from(self.founded_year);
        let (mut weights, mut earned) = (0.0, 0.0);
        for ago in 1..=4 {
            let weight = f64::from(5 - ago);
            weights += weight;
            if now - ago >= founded {
                let ago = ago as usize;
                let profit = self.profit(ago).unwrap_or(0.0);
                earned += weight * (profit - self.line(Line::Interest, ago).unwrap_or(0.0));
            }
        }
        let earned = earned / weights;
        let (more, cash) = (f64::from(more), self.cash());
        let mut interest = (more - self.debt()) * self.mean_bond_rate();
        if cash < 0.0 {
            interest += cash * (market.prime() + 0.03);
        }
        let cover = if interest == 0.0 {
            10.0
        } else {
            earned / -interest
        };
        let mut safe = match cover {
            cover if cover >= 5.0 => 10.0,
            cover if cover > 2.0 => 5.0 + cover,
            cover if cover > 1.0 => 7.0 - (2.0 - cover) * 2.0,
            cover if cover > 0.0 => 5.0 - (1.0 - cover) * 4.0,
            _ => 0.0,
        };
        let age = now - founded;
        if age < 5 {
            safe += (10.0 - safe) * f64::from(5 - age) * 0.1;
        }
        let assets = self.assets(0).unwrap_or(0.0);
        let owed = if assets > 0.0 {
            (self.debt() + more) / assets
        } else {
            1.0
        };
        let sound = match owed {
            owed if owed <= 0.1 => 10.0,
            owed if owed < 0.25 => 10.0 - owed * 4.0,
            owed if owed < 0.5 => 9.0 - (owed - 0.25) * 8.0,
            owed if owed < 0.75 => 7.0 - (owed - 0.5) * 12.0,
            owed if owed < 1.0 => 4.0 - (owed - 0.75) * 16.0,
            _ => 0.0,
        };
        let both = sound * safe / 10.0;
        const ECONOMY: [f64; 5] = [0.8, 0.9, 1.0, 1.1, 1.2];
        let mut rating = ((sound + safe) / 2.0 + 2.0 * both) / 3.0 * ECONOMY[market.economy.min(4)];
        let book = self.book_value(0).unwrap_or(0.0);
        if book < 1_000_000.0 {
            rating -= 10.0 - book / 100_000.0;
        }
        if age < 5 {
            let age = age.max(1);
            rating = (rating - f64::from(5 - age) * 0.5).min(f64::from(age + 5));
        }
        let since = now - self.bankruptcy_year;
        if since < 15 {
            rating *= f64::from(since) * 0.0666;
        }
        rating += f64::from(market.credit_effect);
        ((rating + 0.5) as i32).clamp(0, 10)
    }

    /// The yearly rate a bond is offered at (`0x00427540`).
    pub fn bond_rate(&self, market: &Market, principal: i32) -> f32 {
        let points = 10 - self.credit_rating(market, principal);
        (market.prime() + f64::from(points) / 100.0) as f32
    }

    /// Issues a bond with its fee (`0x004275c0`).
    pub fn issue_bond(&mut self, market: &Market, principal: i32, years: i32) {
        let rate = self.bond_rate(market, principal);
        self.pay(Line::MiscCosts, -f64::from(principal) * BOND_FEE);
        self.note(Line::Cash, f64::from(principal));
        self.note(Line::Bonds, -f64::from(principal));
        self.bonds.push(Bond {
            principal,
            due_year: i32::from(market.year) + years,
            rate,
        });
    }

    /// Repays the bond at a place of the list, before its time for a fee
    /// (`0x00423d70`).
    pub fn repay_bond(&mut self, index: usize, early: bool) {
        if index >= self.bonds.len() {
            return;
        }
        let principal = f64::from(self.bonds.remove(index).principal);
        self.note(Line::Bonds, principal);
        self.note(Line::Cash, -principal);
        if early {
            self.pay(Line::MiscCosts, -principal * BOND_FEE);
        }
    }

    // ---- shares ----------------------------------------------------------

    /// The pressure of trades with so many shares bought more, or sold where it is
    /// less than nothing.
    fn pushed(&self, shares: i64) -> f64 {
        let part = (shares as f64 / f64::from(self.shares.max(1))).clamp(-0.2, 0.2);
        (1.0 - part) * f64::from(self.trade_pressure) + shares as f64
    }

    /// The share price as somebody buys so many shares, or sells them where it is
    /// less than nothing, in whole dollars.
    pub fn price_after(&self, market: &Market, shares: i64) -> i64 {
        let price = self.price_with(market, self.pushed(shares));
        price.unwrap_or(0.0) as i64
    }

    /// Lets a trade move the price.
    pub fn trade(&mut self, market: &Market, shares: i64) {
        self.trade_pressure = self.pushed(shares) as f32;
        self.refresh_price(market);
    }

    /// Writes the present price to the record.
    pub fn refresh_price(&mut self, market: &Market) {
        self.share_price = self.computed_share_price(market).unwrap_or(0.0) as f32;
    }

    /// The price of a share as a year ended, or as it was computed last for the running one.
    pub(super) fn past_share_price(&self, years_ago: usize) -> f64 {
        match years_ago {
            0 => f64::from(self.share_price),
            _ => self.ledger[LINE_SHARE_PRICE]
                .get(years_ago)
                .copied()
                .unwrap_or(0.0),
        }
    }

    /// How many shares are issued or bought back at once: a twentieth, in whole
    /// thousands.
    pub fn block(&self) -> i64 {
        i64::from(self.shares) / 20_000 * 1_000
    }

    /// What the underwriters give for a share of an issue, and what the brokers ask
    /// for one that is bought back.
    pub fn issue_price(&self, market: &Market, shares: i64) -> i64 {
        self.price_after(market, (-shares as f64 * QUOTED) as i64)
    }

    pub fn buy_back_price(&self, market: &Market, shares: i64) -> i64 {
        self.price_after(market, (shares as f64 * QUOTED) as i64)
    }

    /// Whether stock was issued twice within a year.
    pub fn issued_twice(&self, market: &Market) -> bool {
        let late = |at: &Option<i32>| at.is_some_and(|at| market.minutes - at < YEAR_MINUTES);
        self.issued.iter().all(late)
    }

    /// Issues stock with its fee (`0x00427450`).
    pub fn issue_shares(&mut self, market: &Market, shares: i64) {
        self.trade(market, (-shares as f64 * QUOTED) as i64);
        let proceeds = (shares * self.share_price as i64) as f64;
        self.pay(Line::MiscCosts, -proceeds * ISSUE_FEE);
        self.note(Line::Cash, proceeds);
        self.issued = [Some(market.minutes), self.issued[0]];
        self.shares += shares as i32;
    }

    /// Buys back stock with its fee (`0x004273c0`).
    pub fn buy_back(&mut self, market: &Market, shares: i64) {
        self.trade(market, (shares as f64 * QUOTED) as i64);
        let price = (shares * self.share_price as i64) as f64;
        self.pay(Line::MiscCosts, -price * BUY_BACK_FEE);
        self.note(Line::Cash, -price);
        self.shares -= shares as i32;
    }

    // ---- the dividend ----------------------------------------------------

    /// The most the board lets the company pay a share and year (`0x00426260`): by the
    /// best profit and revenue of three years, by the cash, and by a third of last
    /// year's share price.
    pub fn most_dividend(&self, market: &Market) -> f32 {
        let shares = f64::from(self.shares);
        let years = (i32::from(market.year) - i32::from(self.founded_year)).clamp(0, 3) as usize;
        let first = usize::from(market.month != 12);
        let (mut profit, mut revenue) = (0.0_f64, 0.0_f64);
        for ago in first..=years {
            profit = profit.max(self.profit(ago).unwrap_or(0.0));
            revenue = revenue.max(self.revenue(ago).unwrap_or(0.0));
        }
        let mut most = profit.min(profit.max(revenue) / 2.0);
        if years < 2 {
            most = most.max(shares * f64::from(self.first_share_price) * 0.05);
        }
        let price = if years == 0 {
            f64::from(self.first_share_price)
        } else {
            self.ledger[LINE_SHARE_PRICE][1]
        };
        let by_profit = most / (shares + 1.0) * 1.25;
        let least = by_profit.min(self.cash() / (shares + 1.0));
        least.min(price * 0.35).max(0.0) as f32
    }

    /// Pays a quarter of the dividend from the cash, or less or none where the board
    /// finds the company too weak (`0x004276d0`). It is no cost of the year.
    pub fn settle_dividend(&mut self, market: &Market) -> Dividend {
        let mut said = Dividend::None;
        if self.dividend_rate > 0.0 {
            let after = self.cash() - f64::from(self.shares) * f64::from(self.dividend_rate) / 4.0;
            let floor = -self.book_value(0).unwrap_or(0.0) * 0.2;
            let most = self.most_dividend(market);
            if (after < 0.0 && after < floor) || most <= 0.01 {
                self.dividend_rate = 0.0;
                said = Dividend::Suspended;
            } else if most < self.dividend_rate * 0.75 {
                self.dividend_rate = most;
                said = Dividend::Cut {
                    rate: most,
                    share: 0.0,
                    all: 0.0,
                };
            }
        }
        if self.dividend_rate <= 0.0 {
            return said;
        }
        let paid = f64::from(self.dividend_rate) / 4.0;
        let total = f64::from(self.shares) * paid;
        self.note(Line::Cash, -total);
        self.dividends_paid += paid as f32;
        match said {
            Dividend::Cut { rate, .. } => Dividend::Cut {
                rate,
                share: paid,
                all: total,
            },
            _ => Dividend::Paid {
                share: paid,
                all: total,
            },
        }
    }

    // ---- by the month and by the year ------------------------------------

    /// The yearly rate the cash earns, or an overdraft costs (`0x00425a50`).
    pub fn cash_rate(&self, market: &Market) -> f64 {
        if self.cash() < 0.0 {
            let points = 10 - self.credit_rating(market, 0);
            return market.prime() + f64::from(points) / 100.0 + 0.02;
        }
        earned_on_cash(self.cash(), market.prime()).max(0.01)
    }

    /// A month's interest on the cash.
    pub fn settle_cash(&mut self, market: &Market) {
        let interest = self.cash().min(MOST_CASH) * self.cash_rate(market) / 12.0;
        self.pay(Line::Interest, interest);
    }

    /// A quarter's interest on the bonds.
    pub fn settle_bonds(&mut self) {
        let interest = -self.debt() * self.mean_bond_rate() / 4.0;
        if interest != 0.0 {
            self.pay(Line::Interest, interest);
        }
    }

    /// How the shareholders judge the year that ends, and what the chairman's salary is
    /// from it on (`0x00428ad0`). `draw` gives a whole number between two others. The
    /// chairman's bonus, 0 for none.
    pub fn review(&mut self, market: &Market, mut draw: impl FnMut(i32, i32) -> i32) -> i64 {
        let now = i32::from(market.year);
        let age = now - i32::from(self.founded_year);
        let shares = f64::from(self.shares.max(1));
        let price = self.computed_share_price(market).unwrap_or(0.0);
        let (old_price, old_earned) = if age <= 0 {
            (f64::from(self.first_share_price), 1.0)
        } else {
            (
                self.ledger[LINE_SHARE_PRICE][1],
                self.ledger[super::LINE_EARNINGS_PER_SHARE][1],
            )
        };
        let risen = eased(price / old_price.max(0.01) - 1.0);
        let some = |value: f64| if value == 0.0 { 0.01 } else { value };
        let earned = some(self.profit(0).unwrap_or(0.0) / shares);
        let old_earned = some(old_earned);
        let better = match (earned > 0.0, old_earned > 0.0) {
            (true, _) => eased(earned / (old_earned.abs() + 1.0) - 1.0),
            (false, false) => eased(old_earned / (earned - 1.0) - 1.0),
            (false, true) => -1.0,
        } * 0.5;
        // The worse of the two counts for more.
        let sum = if risen < better {
            risen * 4.0 + better * 6.0
        } else {
            risen * 6.0 + better * 4.0
        };
        let sum = sum / 20.0 * 100.0;
        let root = sum.abs().sqrt() * 7.07 * 1.8;
        let mut year = if sum < 0.0 { -root } else { root };
        if (0.5..10.0).contains(&price) && year > 0.0 {
            year *= price / 10.0;
        }
        let part = if age < 3 {
            f64::from(age) * 0.15 * 0.45 + 0.225
        } else {
            0.45
        };
        self.performance = ((1.0 - part) * f64::from(self.performance) + year * part) as i32;

        let old = self.chairman_salary;
        let revenue = self.revenue(0).unwrap_or(0.0).max(0.0);
        let fit = ((revenue.sqrt() + 200.0) * f64::from(self.performance * 3 + 120) * 0.1) as i32;
        let salary = (f64::from(old) * 0.65 + f64::from(fit) * 0.35) as i32;
        let mut salary = ((salary + 500) / 1_000 * 1_000).max(1_000);
        let grade = ((self.performance + 58) / 9).max(0);
        if grade <= 6 {
            salary = salary.min(old);
        } else if grade >= 8 {
            salary = salary.max(old);
        }
        self.chairman_salary = salary;
        let mut bonus = 0;
        if salary >= old
            && grade > 6
            && now - self.bonus_year > 1
            && self.chairman != 0
            && draw(20, 110) < self.performance
        {
            let sum = i64::from(salary) * i64::from(self.performance) / 100_000 + 1_000;
            bonus = sum.max(5_000);
            self.bonus_year = now;
            self.pay(Line::Salaries, -(bonus as f64));
        }
        self.refresh_price(market);
        self.write_figures(market);
        bonus
    }

    /// The figures of the year that ends, per share and others, which later years are
    /// judged by.
    fn write_figures(&mut self, market: &Market) {
        let shares = f64::from(self.shares.max(1));
        let figures = [
            (LINE_SHARE_PRICE, f64::from(self.share_price)),
            (
                super::LINE_BOOK_VALUE_PER_SHARE,
                self.book_value(0).unwrap_or(0.0) / shares,
            ),
            (
                super::LINE_REVENUE_PER_SHARE,
                self.revenue(0).unwrap_or(0.0) / shares,
            ),
            (
                super::LINE_EARNINGS_PER_SHARE,
                self.profit(0).unwrap_or(0.0) / shares,
            ),
            (
                super::LINE_DIVIDEND_PER_SHARE,
                f64::from(self.dividend_rate),
            ),
            (LINE_CREDIT_RATING, f64::from(self.credit_rating(market, 0))),
            (LINE_DIVIDENDS_PAID, f64::from(self.dividends_paid)),
            (LINE_PERFORMANCE, f64::from(self.performance)),
            (LINE_SALARY, f64::from(self.chairman_salary)),
        ];
        for (line, value) in figures {
            self.ledger[line][0] = value;
        }
    }

    /// Turns the page of the ledger to a new year (`0x00425bc0`): the overhead is set
    /// by the last years, bonds that are due are repaid, and dear stock is split. How
    /// many bonds were due, and how many shares there are now for one.
    pub fn turn_the_year(&mut self, market: &Market) -> (usize, i32) {
        self.turn_the_page();
        self.dividends_paid = 0.0;
        self.yearly_overhead = self.next_overhead(market.year);
        let before = self.bonds.len();
        for index in (0..before).rev() {
            if self.bonds[index].due_year == i32::from(market.year) {
                self.repay_bond(index, false);
            }
        }
        self.refresh_price(market);
        let into = self.split(market);
        (before - self.bonds.len(), into)
    }

    /// Each year of the ledger goes one back, and the new one has its balances alone.
    fn turn_the_page(&mut self) {
        for years in &mut self.ledger {
            years.copy_within(0..LEDGER_YEARS - 1, 1);
        }
        for line in &mut self.ledger[Line::ExpressRevenue as usize..=Line::MiscCosts as usize] {
            line[0] = 0.0;
        }
    }

    /// The overhead of a year by the revenue and the profit of the last three: a part
    /// of them that grows by the root of what they are.
    fn next_overhead(&self, year: u16) -> i32 {
        let (mut sum, mut years) = (0, 0);
        for ago in 1..=3_u16 {
            if year.saturating_sub(ago) < self.founded_year {
                continue;
            }
            let ago = usize::from(ago);
            sum = (self.revenue(ago).unwrap_or(0.0) + f64::from(sum)) as i32;
            sum = (self.profit(ago).unwrap_or(0.0) * 1.6 + f64::from(sum)) as i32;
            years += 1;
        }
        let mean = sum / years.max(1);
        let mut percent = f64::from((mean / 100_000).max(1)).sqrt();
        for mark in [10.0, 15.0, 20.0] {
            if percent > mark {
                percent = (percent - mark) / 2.0 + mark;
            }
        }
        ((f64::from(mean) * percent.min(40.0) * 0.01) as i32).max(1_000)
    }

    /// Splits stock that stands over $100 a share, so that it is worth about $50.
    fn split(&mut self, market: &Market) -> i32 {
        if self.share_price <= 100.0 {
            return 1;
        }
        let into = (self.share_price / 50.0) as i32;
        self.shares *= into;
        let part = into as f32;
        self.dividend_rate /= part;
        self.trade_pressure *= part;
        self.dividends_paid /= part;
        self.first_share_price /= part;
        for line in [
            LINE_SHARE_PRICE,
            super::LINE_BOOK_VALUE_PER_SHARE,
            super::LINE_REVENUE_PER_SHARE,
            super::LINE_EARNINGS_PER_SHARE,
            super::LINE_DIVIDEND_PER_SHARE,
            LINE_DIVIDENDS_PAID,
        ] {
            for value in &mut self.ledger[line] {
                *value /= f64::from(into);
            }
        }
        self.refresh_price(market);
        into
    }

    /// Whether the company lost money in each of the last two full years, without
    /// which no judge lets it go bankrupt.
    pub fn lost_two_years(&self, year: u16) -> bool {
        let lost = |ago: usize| self.profit(ago).is_some_and(|profit| profit <= 0.0);
        year.saturating_sub(2) >= self.founded_year && lost(1) && lost(2)
    }

    /// Bankruptcy (`0x00425a90`): half of each bond is void, and of an overdraft; what
    /// cash there is goes, and the creditors get half as many shares again.
    pub fn declare_bankruptcy(&mut self, market: &Market) {
        let owed: i32 = self.bonds.iter().map(|bond| bond.principal).sum();
        for bond in &mut self.bonds {
            bond.principal /= 2;
        }
        self.note(Line::Bonds, f64::from(owed / 2));
        let cash = self.cash();
        self.note(Line::Cash, if cash > 0.0 { -cash } else { -cash / 2.0 });
        self.shares = (f64::from(self.shares) * 1.5 / 1_000.0) as i32 * 1_000;
        self.bankruptcy_year = i32::from(market.year);
        self.refresh_price(market);
    }

    /// The figures a year ended with: the share price, the rating, how the chairman
    /// did and the salary it set. `None` for the running year and beyond the ten kept.
    pub fn figures(&self, years_ago: usize) -> Option<[f64; 4]> {
        (1..LEDGER_YEARS).contains(&years_ago).then(|| {
            [
                LINE_SHARE_PRICE,
                LINE_CREDIT_RATING,
                LINE_PERFORMANCE,
                LINE_SALARY,
            ]
            .map(|line| self.ledger[line][years_ago])
        })
    }
}

#[cfg(test)]
mod tests;
