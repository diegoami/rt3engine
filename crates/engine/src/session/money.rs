//! Bonds, shares and the player's own money in a session (#403,
//! `docs/evidence/money-and-shares-v1.md`): the deals, what is charged and paid by the
//! month and by the quarter, how a year is closed, and the broker's calls.
//!
//! The company's cash stays the session's ([`crate::company::Company`]); its books hold
//! the lines of the ledger, and are balanced with what the session has before a formula
//! reads them.

use std::fmt::Write;

use rt3_kit::companies::{
    Dividend, Finance, Founding, Line, Market, Range, BOND, BOND_FEE, BOND_YEARS, BUY_BACK_FEE,
    ISSUE_FEE, LEAST_ISSUE_PRICE, LEAST_RATING, MONTH_MINUTES, MOST_BONDS,
};

use super::events::Moment;
use super::{Assets, ScenarioDate, Session};
use crate::builders::{FOUNDERS_CASH, MOST_COMPANIES};
use crate::effects::{Concerns, Whose};
use crate::money::{
    Bars, Deal, Loss, MoneyNews, MoneyRefusal, Opening, Purse, Quote, BETWEEN_BANKRUPTCIES,
    COMMISSION, LOT,
};
use crate::prices::Shortfall;
use crate::rng::SplitMix64;

/// The money's own stream of random numbers: whether a chairman gets a bonus.
const DRAWS: u64 = 0x6d6f_6e65_792d_6472;
/// So many emblems the original has for companies, beside a player's own (`0x0047d14e`).
pub const EMBLEMS: u8 = 36;
/// How many years the player's worth is kept.
const YEARS_KEPT: usize = 10;

/// The money of a game: the boot input and the state that follows from it.
#[derive(Debug, Clone)]
pub(super) struct Money {
    /// The rules the game was started with.
    version: u32,
    opening: Opening,
    books: Finance,
    purse: Purse,
    draws: SplitMix64,
    /// The year in which the shareholders warned the player last.
    warned: u32,
    /// The player ran the company before the game began too: it goes on from a save.
    of_the_player: bool,
    /// What the player chose to found the company with, in place of what is proposed.
    chosen: Option<Founding>,
    /// What shareholders think of a player who has lost their company, in percent.
    pub(super) reputation: i32,
}

/// Why a `FoundCompany` was refused, in the order the session checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FoundingRefusal {
    /// The company stands: one is founded before anything else, and not in a game without
    /// money or with a company from the start.
    TooLate,
    /// The window does not offer such sums.
    NotOffered { own: i64, outside: i64 },
    /// The name is none.
    Name(super::NameRefusal),
    /// Another company has it.
    NameTaken,
    /// There are only so many.
    NoSuchEmblem { emblem: u8 },
}

impl FoundingRefusal {
    /// The reason's name, as the message area shows it.
    pub fn name(&self) -> &'static str {
        match self {
            FoundingRefusal::TooLate => "TooLateToFound",
            FoundingRefusal::NotOffered { .. } => "SumNotOffered",
            FoundingRefusal::Name(reason) => reason.name(),
            FoundingRefusal::NameTaken => "NameTaken",
            FoundingRefusal::NoSuchEmblem { .. } => "NoSuchEmblem",
        }
    }
}

impl Money {
    /// A company's money as a game begins, by the rules of a version. The numbers it draws
    /// are its own.
    pub fn begin(version: u32, opening: Opening, year: u16, seed: u64) -> Money {
        let first = ScenarioDate {
            year: u32::from(year),
            month: 1,
        };
        let (books, purse) = opening.begin(version, year, minutes(first, 1));
        Money {
            version,
            opening,
            books,
            purse,
            draws: SplitMix64::new(seed ^ DRAWS),
            warned: 0,
            of_the_player: false,
            chosen: None,
            reputation: 0,
        }
    }

    /// The same with what the player chose to put in and to take.
    fn founded_with(mut self, founding: Founding, year: u16) -> Money {
        let first = ScenarioDate {
            year: u32::from(year),
            month: 1,
        };
        self.books = Finance::founded(1, year, minutes(first, 1), &founding);
        self.purse = Purse::of(self.opening.cash - founding.paid, founding.founders);
        self.chosen = Some(founding);
        self
    }

    /// A saved company keeps the books it had when the player saved.
    pub(super) fn from_save(version: u32, opening: Opening, year: u16, seed: u64) -> Money {
        let mut money = Self::begin(version, opening, year, seed);
        if let Some((books, held)) = &money.opening.company {
            money.books = books.clone();
            money.purse = Purse::of(money.opening.cash, *held);
        } else {
            money.books.active = false;
            money.books.id = 0;
            money.books.shares = 0;
            money.books.set_balance(Line::Cash, 0.0);
            money.purse = Purse::of(money.opening.cash, 0);
        }
        money
    }

    /// The cash that a company founded now starts with.
    pub(super) fn founds_with(&self) -> f64 {
        self.opening.company_cash() as f64
    }

    pub fn purse(&self) -> &Purse {
        &self.purse
    }

    pub fn purse_mut(&mut self) -> &mut Purse {
        &mut self.purse
    }

    /// The books as they stood when they were last worked on: without what the company has
    /// and owes since.
    pub fn books(&self) -> &Finance {
        &self.books
    }

    /// The books of the company as the map or the save has them.
    pub(super) fn first_books(&self) -> Option<&Finance> {
        self.opening.company.as_ref().map(|(books, _)| books)
    }

    pub fn books_mut(&mut self) -> &mut Finance {
        &mut self.books
    }

    pub fn version(&self) -> u32 {
        self.version
    }

    /// Whether the years before the game were the player's too.
    pub fn of_the_player(&self) -> bool {
        self.of_the_player
    }

    /// Takes over the warning that a saved company's record has, and its years.
    pub(super) fn warned_as_saved(&mut self) {
        self.warned = (self.opening.company.as_ref()).map_or(0, |(books, _)| books.warned_in);
        self.of_the_player = true;
    }

    /// Notes that the shareholders warn the player in a year. The year they did before.
    pub fn warn(&mut self, year: u32) -> u32 {
        std::mem::replace(&mut self.warned, year)
    }

    pub fn warned(&self) -> u32 {
        self.warned
    }
}

fn minutes(date: ScenarioDate, day: u32) -> i32 {
    let months = date.year as i32 * 12 + i32::from(date.month) - 1;
    months * MONTH_MINUTES + (day as i32 - 1) * 1_440
}

impl Session {
    /// Has the warning stand that the shareholders gave the player in a save, and the years
    /// before it count, a boot input: after its money and its railways, and before any order,
    /// or `None`.
    pub fn with_the_warning_of_the_save(mut self) -> Option<Session> {
        if !self.orders.is_empty() || self.tick != 0 {
            return None;
        }
        self.money.as_mut()?.warned_as_saved();
        self.boot_digest.take();
        Some(self)
    }

    /// Gives the game bonds, shares and a purse for its player, a boot input: on a map
    /// start with costs and the map's events, before any order, or `None`. The company
    /// starts with the cash it is founded with.
    pub fn with_money(self, opening: Opening) -> Option<Session> {
        self.with_money_of(opening, crate::money::MONEY_VERSION)
    }

    /// The same by the rules of a version.
    pub fn with_money_of(mut self, opening: Opening, version: u32) -> Option<Session> {
        self.start?;
        if !self.orders.is_empty()
            || self.tick != 0
            || self.prices.is_none()
            || !self.has_events()
            || (self.saved_calendar.is_none() && !(0..=100_000_000).contains(&opening.cash))
        {
            return None;
        }
        let money = self.fresh_money(version, opening);
        self.rules.company.initial_cash = if self.saved_calendar.is_some() {
            money.books.cash()
        } else {
            money.opening.company_cash() as f64
        };
        self.money = Some(Box::new(money));
        self.boot_digest.take();
        for company in [&mut self.player, &mut self.competitor] {
            company.cash = self.rules.company.initial_cash;
        }
        if self.scenario.is_some() {
            self.outcome = super::Outcome::Pending;
            self.start_rules();
        }
        Some(self)
    }

    fn fresh_money(&self, version: u32, opening: Opening) -> Money {
        let year = self.start.map_or(0, |start| start.year);
        match self.saved_calendar {
            // A company that is founded in it begins as one of a map does.
            Some(calendar) if self.founds_a_company().is_none() => {
                Money::from_save(version, opening, calendar.current.year, self.rules.seed)
            }
            _ => Money::begin(version, opening, year as u16, self.rules.seed),
        }
    }

    /// The money before the first event.
    pub(super) fn restart_money(&mut self) {
        if let Some(money) = self.money.take() {
            let of_the_player = money.of_the_player;
            let chosen = money.chosen;
            let mut fresh = self.fresh_money(money.version, money.opening);
            if of_the_player {
                fresh.warned_as_saved();
            }
            self.player.cash = self.rules.company.initial_cash;
            if let Some(founding) = chosen {
                let year = self.start.map_or(0, |start| start.year) as u16;
                fresh = fresh.founded_with(founding, year);
                self.player.cash = founding.cash as f64;
            }
            self.money = Some(Box::new(fresh));
        }
    }

    /// Whether the player can still say how their company is founded: before anything else, on
    /// a map or in a save where they have none.
    pub fn may_found(&self) -> bool {
        if self.company_lost().is_some() {
            return self.may_found_another();
        }
        let founds = match self.saved_calendar {
            Some(_) => self.founds_a_company().is_some(),
            None => true,
        };
        let money = self.money.as_ref().filter(|_| founds);
        let first = self.tick == 0 && self.orders.is_empty() && self.guest.is_none();
        first && money.is_some_and(|money| money.opening.company.is_none())
    }

    /// Whether a player who has lost their company can found another: where the map lets them,
    /// and with more than $80,000 to spend (`0x00476d75`).
    fn may_found_another(&self) -> bool {
        let others = self.rivals.as_ref().map_or(0, |rivals| rivals.all.len());
        self.goes_on_without_a_company()
            && !self.bars().unwrap_or_default().another
            && others + 1 < MOST_COMPANIES
            && self.money_to_found_with() >= FOUNDERS_CASH
    }

    /// What the player has to spend on a company: their cash as a game begins, and later what
    /// can be borrowed on their shares too.
    fn money_to_found_with(&self) -> i64 {
        match self.company_lost() {
            None => self.money.as_ref().map_or(0, |money| money.opening.cash),
            Some(Loss::Dismissed) => self.purchasing_power().unwrap_or(0),
            Some(Loss::WoundUp) => {
                let cash = self.purse().map_or(0, |purse| purse.cash);
                cash + self.stakes_power(super::PLAYER.id)
            }
        }
    }

    /// What shareholders think of the player who founds a company, in percent: 0 of one whom
    /// nobody knows.
    pub fn reputation(&self) -> i32 {
        self.money.as_ref().map_or(0, |money| money.reputation)
    }

    /// What the player can put into their company themselves. For each sum the public offers
    /// another range ([`Range::outside_for`], by [`Session::reputation`]).
    pub fn own_money_to_found_with(&self) -> Option<Range> {
        self.may_found()
            .then(|| Range::own(self.money_to_found_with()))
    }

    /// Checks a `FoundCompany` as [`Session::apply`] would, without applying it: what the
    /// company is founded with, and its name as it is kept.
    pub fn check_founding(
        &self,
        (own, outside): (i64, i64),
        name: &str,
        emblem: u8,
    ) -> Result<(Founding, String), FoundingRefusal> {
        if !self.may_found() {
            return Err(FoundingRefusal::TooLate);
        }
        let money = self.money_to_found_with();
        let founding = Founding::chosen_by(money, self.reputation(), own, outside);
        let founding = founding.ok_or(FoundingRefusal::NotOffered { own, outside })?;
        let name = super::names::check_name(name).map_err(FoundingRefusal::Name)?;
        let rivals = self.rivals();
        if !name.is_empty() && rivals.iter().any(|one| one.name == name) {
            return Err(FoundingRefusal::NameTaken);
        }
        if emblem >= EMBLEMS {
            return Err(FoundingRefusal::NoSuchEmblem { emblem });
        }
        Ok((founding, name))
    }

    /// Founds the player's company as they chose, in place of the one that is proposed: the
    /// game begins once more with it.
    pub(super) fn found_company(&mut self, founding: Founding, name: String, emblem: u8) {
        if self.company_lost().is_some() {
            self.found_another(founding);
            self.names.company = Some((name, emblem));
            return;
        }
        if let Some(money) = &mut self.money {
            money.chosen = Some(founding);
        }
        self.start_rules();
        self.names.company = Some((name, emblem));
    }

    /// Whether the game has bonds, shares and a purse for its player.
    pub fn has_money(&self) -> bool {
        self.money.is_some()
    }

    /// The player's own money.
    pub fn purse(&self) -> Option<&Purse> {
        self.money.as_deref().map(|money| &money.purse)
    }

    /// The deals the scenario bars.
    pub fn bars(&self) -> Option<Bars> {
        self.money.as_deref().map(|money| money.opening.bars)
    }

    /// The company's books as they stand now.
    pub fn books(&self) -> Option<Finance> {
        let mut books = self.money.as_deref()?.books.clone();
        self.balance(&mut books);
        Some(books)
    }

    /// Writes what the company has, owes and has hauled to its books.
    fn balance(&self, books: &mut Finance) {
        balance(books, &self.assets());
        if let Some(carriage) = &self.carriage {
            carriage.count_into(books, None);
        }
    }

    /// What the company owes on its bonds.
    pub(super) fn bonds_owed(&self) -> f64 {
        let bonds = self.money.iter().flat_map(|money| &money.books.bonds);
        bonds
            .map(|bond| f64::from(bond.principal))
            .fold(0.0, |a, b| a + b)
    }

    /// Works on balanced books, and takes over what became of the company's cash and
    /// sums.
    pub(super) fn with_books<R>(
        &mut self,
        work: impl FnOnce(&mut Finance, &mut Purse, &mut SplitMix64) -> R,
    ) -> Option<R> {
        let mut books = self.books()?;
        let before = books.lifetime_sums();
        let money = self.money.as_deref_mut()?;
        let done = work(&mut books, &mut money.purse, &mut money.draws);
        let after = books.lifetime_sums();
        self.player.cash = books.cash();
        self.player.revenue += after[0] - before[0];
        self.player.costs += after[1] - before[1];
        money.books = books;
        Some(done)
    }

    /// Writes what the session itself took or paid to a line of the ledger.
    pub(super) fn note_line(&mut self, line: Line, amount: f64) {
        if let Some(money) = &mut self.money {
            money.books.note(line, amount);
        }
    }

    /// The day of the month, 1 to 28.
    pub(super) fn day(&self) -> u32 {
        if let Some(minute) = self.saved_calendar.and_then(|_| self.calendar_minute()) {
            return (minute % MONTH_MINUTES as u64 / 1440) as u32 + 1;
        }
        let month = u64::from(self.rules.ticks_per_month);
        (self.tick % month * 28 / month) as u32 + 1
    }

    /// What share prices and rates hang on beside the company, on a day.
    pub(super) fn market_on(&self, date: ScenarioDate, day: u32) -> Market {
        self.market_of(None, date, day)
    }

    /// The same of another company than the one looked at.
    pub(super) fn market_of(&self, whose: Option<Whose>, date: ScenarioDate, day: u32) -> Market {
        let economy = self.economy_state().unwrap_or(2);
        let standing = self.events.as_ref().map(|events| &events.standing);
        let standing = standing.map(|standing| standing.seen_by(whose));
        let sum = |key: &str| standing.as_ref().map_or(0, |all| all.sum(key, true));
        Market {
            year: date.year as u16,
            month: date.month,
            day: day as u8,
            minutes: minutes(date, day),
            economy,
            prime_rate: Market::prime_in(economy),
            share_price_factor: standing
                .as_ref()
                .map_or(1.0, |all| all.factor("stock-price", Concerns::COMPANY)),
            credit_effect: sum("credit-rating"),
            prime_effect: sum("prime-rate"),
        }
    }

    /// The same now; `None` without a date.
    pub fn money_market(&self) -> Option<Market> {
        Some(self.market_on(self.date()?, self.day()))
    }

    /// The price of a share of the company on a date of the rules: now, or as the
    /// period that is judged ended.
    pub(super) fn share_price_on(&self, date: ScenarioDate) -> Option<i64> {
        let day = if self.date() == Some(date) {
            self.day()
        } else {
            28
        };
        let price = self
            .books()?
            .computed_share_price(&self.market_on(date, day))?;
        Some(price as i64)
    }

    /// The price of a share of the company now.
    pub fn share_price(&self) -> Option<i64> {
        self.share_price_on(self.date()?)
    }

    /// The company's credit rating now, 0 to 10.
    pub fn credit_rating(&self) -> Option<i32> {
        Some(self.books()?.credit_rating(&self.money_market()?, 0))
    }

    /// The company's credit rating as a loan, or paying one back, would leave it; `None`
    /// for another deal and for one that is refused.
    pub fn credit_after(&self, deal: Deal) -> Option<i32> {
        self.quote(deal).ok()?;
        let (mut books, market) = (self.books()?, self.money_market()?);
        match deal {
            Deal::IssueBond => books.issue_bond(&market, BOND, BOND_YEARS),
            Deal::RepayBond(index) => books.repay_bond(index, true),
            _ => return None,
        }
        Some(books.credit_rating(&market, 0))
    }

    /// The most a share the board lets the company pay in a year, in cents.
    pub fn most_dividend(&self) -> Option<u32> {
        let most = self.books()?.most_dividend(&self.money_market()?);
        Some((f64::from(most) * 100.0 + 1e-3) as u32)
    }

    // ---- deals -----------------------------------------------------------

    /// What a deal would come to, or why it is refused, as [`Session::apply`] would.
    pub fn quote(&self, deal: Deal) -> Result<Quote, MoneyRefusal> {
        let nothing = MoneyRefusal::NotInThisGame;
        let money = self.money.as_deref().ok_or(nothing.clone())?;
        let others = matches!(
            deal,
            Deal::BuySharesOf { .. }
                | Deal::SellSharesOf { .. }
                | Deal::OfferMerger { .. }
                | Deal::BuyRailway { .. }
                | Deal::TakeOver { .. }
        );
        if others {
            return self.quote_with_others(deal);
        }
        if self.company_lost().is_some() && !matches!(deal, Deal::SellShares(_)) {
            return Err(MoneyRefusal::NoCompany);
        }
        let books = self.books().ok_or(nothing.clone())?;
        let market = self.money_market().ok_or(nothing)?;
        let (bars, purse) = (money.opening.bars, &money.purse);
        let barred = match deal {
            Deal::IssueBond | Deal::RepayBond(_) => bars.bonds,
            Deal::IssueShares | Deal::BuyBackShares => bars.stock,
            Deal::SetDividend(_) => bars.dividend,
            Deal::Bankruptcy => bars.bankruptcy,
            // Those of other companies were gone through above.
            _ => bars.trading,
        };
        if barred {
            return Err(MoneyRefusal::Barred);
        }
        let cash = books.cash();
        let public = i64::from(books.shares) - purse.shares - self.held_by_others();
        let mut quote = Quote {
            deal,
            shares: 0,
            price: 0,
            sum: 0,
            fee: 0,
            rate: 0.0,
            margin: false,
            left: cash as i64,
        };
        let part = |sum: i64, of: f64| (sum as f64 * of) as i64;
        match deal {
            Deal::IssueBond => {
                if books.bonds.len() >= MOST_BONDS {
                    return Err(MoneyRefusal::ManyBonds);
                }
                let rating = books.credit_rating(&market, 0);
                if rating < LEAST_RATING {
                    return Err(MoneyRefusal::PoorCredit { rating });
                }
                quote.sum = i64::from(BOND);
                quote.fee = part(quote.sum, BOND_FEE);
                quote.rate = f64::from(books.bond_rate(&market, BOND));
                quote.left = (cash + (quote.sum - quote.fee) as f64) as i64;
            }
            Deal::RepayBond(index) => {
                let bond = books.bonds.get(index).ok_or(MoneyRefusal::NoSuchBond)?;
                quote.sum = i64::from(bond.principal);
                quote.fee = part(quote.sum, BOND_FEE);
                quote.rate = f64::from(bond.rate);
                // The fee can overdraw the cash, the bond cannot.
                if cash < quote.sum as f64 {
                    return Err(MoneyRefusal::CompanyShort(short(quote.sum, cash)));
                }
                quote.left = (cash - (quote.sum + quote.fee) as f64) as i64;
            }
            Deal::IssueShares => {
                quote.shares = books.block().max(LOT);
                quote.price = books.issue_price(&market, quote.shares);
                if quote.price < LEAST_ISSUE_PRICE {
                    return Err(MoneyRefusal::WeakPrice { price: quote.price });
                }
                if books.issued_twice(&market) {
                    return Err(MoneyRefusal::IssuedTwice);
                }
                quote.sum = quote.shares * quote.price;
                quote.fee = part(quote.sum, ISSUE_FEE);
                quote.left = (cash + (quote.sum - quote.fee) as f64) as i64;
            }
            Deal::BuyBackShares => {
                let wanted = books.block();
                let near = books.buy_back_price(&market, wanted) as f64 * 1.2;
                let afford = (cash / near.max(1.0)) as i64;
                let mut shares = wanted.min(afford.max(0) / LOT * LOT).max(LOT);
                shares = shares.min(public);
                if shares == 0 {
                    return Err(MoneyRefusal::NonePublic);
                }
                if shares >= i64::from(books.shares) {
                    return Err(MoneyRefusal::LastShares);
                }
                let asked = books.buy_back_price(&market, shares);
                let whole = |shares: i64| (asked * shares) as f64 * (1.0 + BUY_BACK_FEE);
                while whole(shares) > cash && shares > LOT {
                    shares -= LOT;
                }
                if whole(shares) > cash {
                    let cost = whole(shares).ceil() as i64;
                    return Err(MoneyRefusal::CompanyShort(short(cost, cash)));
                }
                quote.shares = shares;
                quote.price = books.buy_back_price(&market, shares);
                quote.sum = quote.shares * quote.price;
                quote.fee = part(quote.sum, BUY_BACK_FEE);
                quote.left = (cash - (quote.sum + quote.fee) as f64) as i64;
            }
            Deal::SetDividend(cents) => {
                let most = books.most_dividend(&market).max(books.dividend_rate);
                if f64::from(cents) / 100.0 > f64::from(most) + 1e-6 {
                    let most = (f64::from(most) * 100.0 + 1e-3) as u32;
                    return Err(MoneyRefusal::HighDividend { most });
                }
                quote.shares = i64::from(books.shares);
                quote.sum = quote.shares * i64::from(cents) / 100;
            }
            Deal::Bankruptcy => {
                let last = books.bankruptcy_year;
                let year = i32::from(market.year);
                if last > 0 && year - last < BETWEEN_BANKRUPTCIES {
                    let until = last + BETWEEN_BANKRUPTCIES;
                    return Err(MoneyRefusal::BankruptBefore { until });
                }
                if !books.lost_two_years(market.year) {
                    return Err(MoneyRefusal::NoLosses);
                }
                quote.sum = books.debt() as i64 / 2;
                quote.left = if cash > 0.0 { 0 } else { (cash / 2.0) as i64 };
            }
            Deal::BuyShares(shares) => {
                if public <= 0 {
                    return Err(MoneyRefusal::NonePublic);
                }
                let most = purse.lot().min(public);
                if shares < 1 || shares % LOT != 0 || shares > most {
                    return Err(MoneyRefusal::BadLot { most });
                }
                // What it costs is judged by the price before it moves.
                let now = books.price_after(&market, 0);
                let power = purse.power(now) + self.stakes_power(super::PLAYER.id);
                let asked = now * shares;
                let short = Shortfall {
                    cost: asked,
                    cash: power,
                };
                if asked > purse.cash.min(power) {
                    if bars.margin {
                        let cash = purse.cash;
                        return Err(MoneyRefusal::MarginBarred(Shortfall { cash, ..short }));
                    }
                    if asked > power {
                        return Err(MoneyRefusal::PlayerShort(short));
                    }
                    quote.margin = true;
                }
                quote.shares = shares;
                quote.price = books.price_after(&market, shares);
                quote.sum = quote.price * shares;
                quote.fee = part(quote.sum, 1.0 + COMMISSION) - quote.sum;
                quote.left = purse.cash - quote.sum - quote.fee;
            }
            Deal::SellShares(shares) => {
                if purse.shares <= 0 {
                    return Err(MoneyRefusal::NoneHeld);
                }
                let most = purse.lot().min(purse.shares);
                if shares < 1 || shares % LOT != 0 || shares > most {
                    return Err(MoneyRefusal::BadLot { most });
                }
                quote.shares = shares;
                quote.price = books.price_after(&market, -shares);
                quote.sum = quote.price * shares;
                quote.fee = quote.sum - part(quote.sum, 1.0 - COMMISSION);
                quote.left = purse.cash + quote.sum - quote.fee;
            }
            Deal::BuySharesOf { .. }
            | Deal::SellSharesOf { .. }
            | Deal::OfferMerger { .. }
            | Deal::BuyRailway { .. }
            | Deal::TakeOver { .. } => {}
        }
        Ok(quote)
    }

    /// How many shares the player's next purchase is of: as many at once as the
    /// original gives, or fewer where the money does not do for it.
    pub fn lot_to_buy(&self) -> i64 {
        let most = self.purse().map_or(LOT, Purse::lot);
        let lots = (1..=most / LOT).rev().map(|lot| lot * LOT);
        let able = |lot: &i64| self.quote(Deal::BuyShares(*lot)).is_ok();
        lots.into_iter().find(able).unwrap_or(LOT)
    }

    /// Makes a deal.
    pub(super) fn deal(&mut self, deal: Deal) -> Result<(), MoneyRefusal> {
        let quote = self.quote(deal)?;
        if self.deal_with_others(deal, &quote) {
            return Ok(());
        }
        let market = self.money_market().ok_or(MoneyRefusal::NotInThisGame)?;
        self.with_books(|books, purse, _| match deal {
            Deal::IssueBond => books.issue_bond(&market, BOND, BOND_YEARS),
            Deal::RepayBond(index) => books.repay_bond(index, true),
            Deal::IssueShares => books.issue_shares(&market, quote.shares),
            Deal::BuyBackShares => books.buy_back(&market, quote.shares),
            Deal::SetDividend(cents) => books.dividend_rate = cents as f32 / 100.0,
            Deal::Bankruptcy => books.declare_bankruptcy(&market),
            Deal::BuyShares(shares) => {
                books.trade(&market, shares);
                (purse.shares, purse.cash) = (purse.shares + shares, quote.left);
            }
            Deal::SellShares(shares) => {
                books.trade(&market, -shares);
                (purse.shares, purse.cash) = (purse.shares - shares, quote.left);
            }
            _ => {}
        });
        self.check_margin();
        Ok(())
    }

    // ---- the calendar ----------------------------------------------------

    /// The moments of a month's end that only a game with money has, put where the
    /// original has them: the year is judged before its last events, and the month's
    /// charges come before its first.
    pub(super) fn with_the_months_money(
        &self,
        moments: Vec<Moment>,
        ending: Option<ScenarioDate>,
        begins: Option<ScenarioDate>,
    ) -> Vec<Moment> {
        use rt3_kit::events::scenario::Trigger;
        let (true, Some(ending), Some(begins)) = (self.has_money(), ending, begins) else {
            return moments;
        };
        let is = |moment: &Moment, wanted: Trigger| matches!(moment, Moment::Judge { trigger, .. } if *trigger == wanted);
        let mut all = Vec::with_capacity(moments.len() + 3);
        for moment in moments {
            if is(&moment, Trigger::YearEnd) {
                all.push(Moment::Review { date: ending });
            }
            if is(&moment, Trigger::MonthBeginning) {
                all.push(Moment::Charges { date: begins });
                all.extend([moment, Moment::Margin]);
                continue;
            }
            all.push(moment);
        }
        all
    }

    /// The charges and the payments of a month, as it begins (`0x004276d0`,
    /// `0x00476560`).
    ///
    /// What was paid a share, if a dividend was due.
    pub(super) fn charge_month(&mut self, date: ScenarioDate) -> f64 {
        let own = self.guest.is_none();
        let lost = self.company_lost().filter(|_| own);
        if lost == Some(Loss::WoundUp) {
            self.charge_a_purse(date);
            return 0.0;
        }
        let market = self.market_on(date, 1);
        let mut upkeep = self.upkeep_by_kind().map(|yearly| yearly / 12.0);
        let by_the_week = self.bills_by_the_week();
        if by_the_week {
            // The trains have bills of their own.
            upkeep[2] = 0.0;
        }
        let overhead = self.dearness("company-overhead");
        let events = self.events.as_ref();
        // The company's own effects are not its chairman's.
        let points = events.map_or(0, |e| e.standing.sum("prime-rate", false));
        let prime = f64::from(market.prime_rate) + f64::from(points) / 100.0;
        let dividend = self.with_books(|books, purse, _| {
            let lines = [
                Line::TrackMaintenance,
                Line::StationMaintenance,
                Line::TrainMaintenance,
            ];
            for (line, sum) in lines.into_iter().zip(upkeep) {
                books.pay(line, -sum);
            }
            let sum = f64::from(books.yearly_overhead) / 12.0 * overhead;
            books.pay(Line::Overhead, -sum);
            books.settle_cash(&market);
            let mut dividend = Dividend::None;
            if date.month.is_multiple_of(3) {
                books.settle_bonds();
                dividend = books.settle_dividend(&market);
                if let Dividend::Paid { share, .. } | Dividend::Cut { share, .. } = dividend {
                    purse.cash += (purse.shares as f64 * share) as i64;
                }
            }
            let salary = f64::from(books.chairman_salary) / 12.0;
            books.pay(Line::Salaries, -salary);
            if lost.is_none() {
                purse.cash += salary as i64;
            }
            books.trade_pressure = (f64::from(books.trade_pressure) * 0.9) as f32;
            books.refresh_price(&market);
            purse.cash += purse.interest(prime);
            dividend
        });
        if dividend.is_some() && !by_the_week {
            self.record_train_upkeep();
        }
        match dividend {
            Some(Dividend::Suspended) => self.tell_money(MoneyNews::DividendSuspended),
            Some(Dividend::Cut { rate, .. }) => {
                let cents = (f64::from(rate) * 100.0).round() as u32;
                self.tell_money(MoneyNews::DividendCut { cents });
            }
            _ => {}
        }
        match dividend {
            Some(Dividend::Paid { share, .. } | Dividend::Cut { share, .. }) => share,
            _ => 0.0,
        }
    }

    /// A month's interest on the player's own cash, for one who has no company.
    fn charge_a_purse(&mut self, date: ScenarioDate) {
        let prime = f64::from(self.market_on(date, 1).prime_rate);
        if let Some(money) = &mut self.money {
            money.purse.cash += money.purse.interest(prime);
        }
    }

    /// The shareholders judge the year that ends.
    pub(super) fn review_year(&mut self, date: ScenarioDate) {
        if self.guest.is_none() && self.company_lost().is_some() {
            return;
        }
        let market = self.market_on(date, 28);
        let bonus = self.with_books(|books, purse, draws| {
            let bonus = books.review(&market, |low, high| draws.between(low, high));
            purse.cash += bonus;
            bonus
        });
        if let Some(sum) = bonus.filter(|sum| *sum > 0) {
            self.tell_money(MoneyNews::Bonus { sum });
        }
    }

    /// The books of the year are closed, and the player's worth is noted. How many shares
    /// there are for one now.
    pub(super) fn close_money_year(&mut self) -> i64 {
        let Some(date) = self.date() else {
            return 1;
        };
        let market = self.market_on(date, 1);
        let turned = self.with_books(|books, purse, _| {
            let owed = books.debt();
            let (count, into) = books.turn_the_year(&market);
            purse.shares *= i64::from(into);
            let stock = purse.stock(f64::from(books.share_price) as i64);
            purse.years.insert(0, [purse.cash, stock]);
            purse.years.truncate(YEARS_KEPT);
            (count, (owed - books.debt()) as i64, into)
        });
        let Some((count, sum, into)) = turned else {
            return 1;
        };
        if count > 0 {
            self.tell_money(MoneyNews::BondsDue { count, sum });
        }
        if into > 1 {
            self.tell_money(MoneyNews::Split { into });
        }
        i64::from(into)
    }

    /// The broker looks whether the player's shares still secure what was borrowed
    /// (`0x004771e0`): asks for it by the end of the next month, and then sells.
    pub(super) fn check_margin(&mut self) {
        if self.deals_in_others() {
            self.check_the_players_margin();
            return;
        }
        let (Some(price), Some(purse)) = (self.share_price(), self.purse()) else {
            return;
        };
        let (short, called, month) = (purse.power(price), purse.called, self.month());
        if short >= 0 || purse.shares <= 0 {
            self.set_called(None);
            return;
        }
        match called {
            None => {
                self.set_called(Some(month + 2));
                self.tell_money(MoneyNews::MarginCall { short: -short });
            }
            Some(until) if month < until => {}
            Some(_) => {
                let mut sold = 0;
                while let (Some(market), Some(price), Some(purse)) =
                    (self.money_market(), self.share_price(), self.purse())
                {
                    if purse.shares <= 0 || purse.power(price) >= 0 {
                        break;
                    }
                    let lot = purse.shares.min(LOT);
                    self.with_books(|books, purse, _| {
                        books.trade(&market, -lot);
                        let sum = lot * f64::from(books.share_price) as i64;
                        purse.shares -= lot;
                        purse.cash += (sum as f64 * (1.0 - COMMISSION)) as i64;
                    });
                    sold += lot;
                }
                self.set_called(None);
                self.tell_money(MoneyNews::SoldByBroker { shares: sold });
            }
        }
    }

    pub(super) fn set_called(&mut self, called: Option<u32>) {
        if let Some(money) = &mut self.money {
            money.purse.called = called;
        }
    }

    /// An event gives the player cash, or takes it, or sets it.
    pub(super) fn change_purse(&mut self, value: i32, sets: bool) {
        if let Some(money) = &mut self.money {
            let sum = i64::from(value);
            money.purse.cash = if sets { sum } else { money.purse.cash + sum };
        }
    }

    /// The boot input's line of the digest.
    pub(super) fn money_boot_line(&self) -> Option<String> {
        let money = self.money.as_deref()?;
        let version = money.version;
        let opening = money.opening.canonical_of(version);
        Some(format!("money {version} {opening}"))
    }

    /// The money's part of the session's digest.
    pub(super) fn write_money(&self, out: &mut String) {
        let (Some(money), Some(books)) = (self.money.as_deref(), self.books()) else {
            return;
        };
        write_state(out, money, &books);
        if money.version >= 2 {
            writeln!(out, "warned {}", money.warned).unwrap();
            if money.reputation != 0 {
                writeln!(out, "reputation {}", money.reputation).unwrap();
            }
            if money.of_the_player {
                writeln!(out, "of the player before").unwrap();
            }
        }
    }
}

/// Writes what a company has and owes to its books.
pub(super) fn balance(books: &mut Finance, assets: &Assets) {
    for (line, value) in [
        (Line::Cash, assets.cash),
        (Line::Stations, assets.stations),
        (Line::Track, assets.track),
        (Line::Trains, assets.trains),
        (Line::IndustryBuildings, assets.industry),
        (Line::Bonds, -assets.bonds),
    ] {
        books.set_balance(line, value);
    }
}

/// The money's text in the digest. `books` have what the company has and owes in them.
pub(super) fn write_state(out: &mut String, money: &Money, books: &Finance) {
    let issued = books
        .issued
        .map(|at| at.map_or("never".to_string(), |at| at.to_string()));
    writeln!(
        out,
        "money {} {:08x} {:08x} {:08x} {:08x} {:08x} {} {} {} {} {} {} {:016x}",
        books.shares,
        books.first_share_price.to_bits(),
        books.share_price.to_bits(),
        books.dividend_rate.to_bits(),
        books.dividends_paid.to_bits(),
        books.trade_pressure.to_bits(),
        books.chairman_salary,
        books.yearly_overhead,
        books.performance,
        books.bonus_year,
        books.bankruptcy_year,
        issued.join(" "),
        money.draws.state
    )
    .unwrap();
    for bond in &books.bonds {
        let rate = bond.rate.to_bits();
        writeln!(out, "bond {} {} {rate:08x}", bond.principal, bond.due_year).unwrap();
    }
    out.push_str(&books.canonical_ledger());
    out.push_str(&money.purse.canonical());
}

fn short(cost: i64, cash: f64) -> Shortfall {
    Shortfall {
        cost,
        cash: cash.floor() as i64,
    }
}
