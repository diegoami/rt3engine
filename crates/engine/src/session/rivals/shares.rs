//! Shares of companies that others run (#433, `docs/evidence/mergers-v1.md`): who holds
//! them, what the player pays for some and gets for them, what they bring, and how those
//! deal whom no person plays.
//!
//! What a chairman holds of the company they run is in its purse, as the player's is in the
//! session's. All else is in [`Stakes`], by the player's number: a chairman who loses their
//! company keeps them.

use super::*;
use crate::dealing::{self, Means, Stock, Taste, Trade};
use crate::money::{lot, Deal, MoneyNews, MoneyRefusal, Quote, LOT};
use crate::prices::Shortfall;
use rt3_kit::companies::Market;

/// The player's number among the players.
const YOU: i32 = super::PLAYER;

/// Shares that players hold of companies they do not run, by player and company.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::session) struct Stakes(BTreeMap<(i32, u32), i64>);

impl Stakes {
    pub fn of(&self, player: i32, company: u32) -> i64 {
        self.0.get(&(player, company)).copied().unwrap_or(0)
    }

    /// All that a player holds.
    fn held_by(&self, player: i32) -> impl Iterator<Item = (u32, i64)> + '_ {
        let own = self.0.range((player, 0)..=(player, u32::MAX));
        own.map(|((_, company), shares)| (*company, *shares))
    }

    /// Who holds how much of a company.
    fn holders(&self, company: u32) -> impl Iterator<Item = (i32, i64)> + '_ {
        let all = self.0.iter().filter(move |((_, of), _)| *of == company);
        all.map(|((player, _), shares)| (*player, *shares))
    }

    /// All shares of a company that they hold together.
    pub fn all_in(&self, company: u32) -> i64 {
        self.holders(company).map(|(_, shares)| shares.max(0)).sum()
    }

    /// All shares of a company that were sold short (`0x00426150`).
    fn short_of(&self, company: u32) -> i64 {
        self.holders(company)
            .map(|(_, shares)| (-shares).max(0))
            .sum()
    }

    pub fn who_has(&self, company: u32) -> Vec<(i32, i64)> {
        self.holders(company).collect()
    }

    pub fn add(&mut self, player: i32, company: u32, shares: i64) {
        let held = self.of(player, company) + shares;
        match held {
            0 => self.0.remove(&(player, company)),
            _ => self.0.insert((player, company), held),
        };
    }

    /// Takes all shares of a company away. Who had how many.
    pub fn forget(&mut self, company: u32) -> Vec<(i32, i64)> {
        let had = self.who_has(company);
        self.0.retain(|(_, of), _| *of != company);
        had
    }

    pub fn write(&self, out: &mut String) {
        for ((player, company), shares) in &self.0 {
            writeln!(out, "stake {player} {company} {shares}").unwrap();
        }
    }
}

/// Who is short of what among those whom no person plays, and what each has.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShareDeals {
    /// By player and company, how many shares.
    pub short: Vec<((i32, u32), i64)>,
    /// By player, their cash and shares.
    pub worth: Vec<(i32, i64)>,
    /// Shares that brokers sold or bought back since the game began, for what was owed, and
    /// those bought back because the public had too few.
    pub by_brokers: i64,
    pub squeezed: i64,
}

/// A company whose shares are dealt in, with its books balanced.
struct Listed {
    id: u32,
    books: Finance,
    market: Market,
    /// Shares that no player has.
    public: i64,
    /// Shares that were sold short.
    short: i64,
}

impl Listed {
    /// Fewer than so many can be sold short yet (`0x00429910`): half of what the public has
    /// for a person, a quarter for others, less what is short. Below nothing, somebody has
    /// to buy back.
    fn room(&self, person: bool) -> i64 {
        self.public / if person { 2 } else { 4 } - self.short
    }
}

/// A company as those see it who deal in its shares for a whole month.
struct Ticker {
    listed: Listed,
    worth: f64,
    /// The price now, and after a thousand shares are bought or sold.
    prices: [i64; 3],
    traded: bool,
}

impl Ticker {
    fn of(listed: Listed) -> Ticker {
        let worth = listed.books.dealers_value(&listed.market).unwrap_or(0.0);
        let mut one = Ticker {
            listed,
            worth,
            prices: [0; 3],
            traded: false,
        };
        one.look();
        one
    }

    fn look(&mut self) {
        let (books, market) = (&self.listed.books, &self.listed.market);
        self.prices = [0, LOT, -LOT].map(|shares| books.price_after(market, shares));
    }

    /// Lets so many shares be bought, or sold where it is less than nothing, by somebody who
    /// holds so many. The price paid.
    fn trade(&mut self, shares: i64, held: i64) -> i64 {
        self.listed.books.trade(&self.listed.market, shares);
        let now = held + shares;
        self.listed.public -= now.max(0) - held.max(0);
        self.listed.short += (-now).max(0) - (-held).max(0);
        self.traded = true;
        self.look();
        self.listed.books.share_price as i64
    }
}

/// What somebody who deals in shares has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wealth {
    /// `None` for the player.
    pub player: Option<i32>,
    /// The other company they run.
    pub runs: Option<u32>,
    pub cash: i64,
    pub shares: i64,
}

impl Session {
    /// Whether the player and all others can deal in the shares of every company, and
    /// companies can be bought.
    pub fn deals_in_others(&self) -> bool {
        self.rivals.as_ref().is_some_and(|all| all.start.deal())
    }

    /// Whether the rules the game was begun with know of selling short.
    pub(super) fn sells_short_by_its_rules(&self) -> bool {
        let money = self.money.as_deref();
        money.is_some_and(|money| money.version() >= crate::money::SHORT_VERSION)
    }

    /// The number of the player's company.
    pub fn own_number(&self) -> u32 {
        self.own_party().id as u32
    }

    /// The shares of the player's company that other players hold.
    pub(in crate::session) fn held_by_others(&self) -> i64 {
        let Some(rivals) = &self.rivals else {
            return 0;
        };
        rivals.stakes.all_in(rivals.own() as u32)
    }

    /// The shares of another company that the player holds.
    pub fn shares_of(&self, company: u32) -> i64 {
        let rivals = self.rivals.as_ref();
        rivals.map_or(0, |rivals| rivals.stakes.of(YOU, company))
    }

    /// Every company whose shares can be had now, the player's too.
    fn listed(&self, company: u32) -> Option<Listed> {
        let rivals = self.rivals.as_ref()?;
        let held = rivals.stakes.all_in(company);
        let (books, market, own) = if company == rivals.own() as u32 {
            if self.company_lost() == Some(crate::money::Loss::WoundUp) {
                return None;
            }
            let own = self.purse()?.shares;
            (self.books()?, self.money_market()?, own)
        } else {
            let one = &rivals.all[rivals.place(company as i32)?];
            let own = one.purse().map_or(0, |purse| purse.shares);
            (one.books()?, self.market_for(one)?, own)
        };
        Some(Listed {
            id: company,
            public: i64::from(books.shares) - own - held,
            short: rivals.stakes.short_of(company),
            books,
            market,
        })
    }

    /// The numbers of all companies that go on, in their order.
    fn companies_listed(&self) -> Vec<u32> {
        let parties = self.parties().into_iter();
        parties
            .filter_map(|party| u32::try_from(party.id).ok())
            .collect()
    }

    /// What a player's shares of companies they do not run are worth now.
    pub(in crate::session) fn stakes_worth(&self, player: i32) -> i64 {
        self.stakes_by_worth(player).iter().sum()
    }

    fn stakes_by_worth(&self, player: i32) -> Vec<i64> {
        let Some(rivals) = &self.rivals else {
            return Vec::new();
        };
        let held = rivals.stakes.held_by(player);
        let worth = held.filter_map(|(company, shares)| {
            let one = self.listed(company)?;
            Some(shares * one.books.price_after(&one.market, 0))
        });
        worth.collect()
    }

    /// What those shares let a player spend (`0x004763b0`): half of their worth, and one and
    /// a half times what is sold short less.
    pub(in crate::session) fn stakes_power(&self, player: i32) -> i64 {
        let worth = self.stakes_by_worth(player);
        let short: i64 = worth.iter().filter(|worth| **worth < 0).sum();
        worth.iter().sum::<i64>() / 2 + short
    }

    /// The player's shares of other companies: each with how many, and what one costs now.
    pub fn stakes(&self) -> Vec<(u32, i64, i64)> {
        let Some(rivals) = &self.rivals else {
            return Vec::new();
        };
        let held = rivals.stakes.held_by(YOU);
        held.filter_map(|(company, shares)| {
            let one = self.listed(company)?;
            Some((company, shares, one.books.price_after(&one.market, 0)))
        })
        .collect()
    }

    /// Everybody who deals in shares, the player (`None`) first: their number, the company they
    /// run, their cash, and what all their shares are worth now.
    pub fn everybody(&self) -> Vec<Wealth> {
        let worth = |company: u32, purse: &Purse| {
            let one = self.listed(company)?;
            Some(purse.stock(one.books.price_after(&one.market, 0)))
        };
        let own = self
            .purse()
            .zip(self.share_price())
            .map(|(purse, price)| Wealth {
                player: None,
                runs: None,
                cash: purse.cash,
                shares: purse.stock(price) + self.stakes_worth(YOU),
            });
        let rivals = self.rivals.iter().flat_map(|rivals| &rivals.all);
        let runs = rivals.filter(|one| one.ended.is_none()).filter_map(|one| {
            let (player, purse) = (one.whose().player, one.purse()?);
            (player != 0).then(|| Wealth {
                player: Some(player),
                runs: Some(one.id),
                cash: purse.cash,
                shares: worth(one.id, purse).unwrap_or(0) + self.stakes_worth(player),
            })
        });
        let lone = self.rivals.iter().flat_map(|rivals| &rivals.lone);
        let lone = lone.map(|one| Wealth {
            player: Some(one.id),
            runs: None,
            cash: one.cash,
            shares: self.stakes_worth(one.id),
        });
        own.into_iter().chain(runs).chain(lone).collect()
    }

    /// What the player owns beside the company: cash, and all their shares at what they cost
    /// now.
    pub fn net_worth(&self) -> Option<i64> {
        let price = self.share_price()?;
        Some(self.purse()?.net_worth(price) + self.stakes_worth(YOU))
    }

    /// What the player can spend on shares: the cash, and half of what all their shares are
    /// worth, which a broker lends.
    pub fn purchasing_power(&self) -> Option<i64> {
        let price = self.share_price()?;
        Some(self.purse()?.power(price) + self.stakes_power(YOU))
    }

    // ---- the player's own deals -------------------------------------------

    /// What a deal in another company's shares comes to, or why it is refused.
    pub(super) fn quote_shares(&self, deal: Deal) -> Result<Quote, MoneyRefusal> {
        let (company, shares, buys) = match deal {
            Deal::BuySharesOf { company, shares } => (company, shares, true),
            Deal::SellSharesOf { company, shares } => (company, shares, false),
            _ => return Err(MoneyRefusal::NotInThisGame),
        };
        let bars = self.bars().unwrap_or_default();
        if bars.trading {
            return Err(MoneyRefusal::Barred);
        }
        let own = self.own_number() == company;
        let one = self.listed(company).filter(|_| !own);
        let one = one.ok_or(MoneyRefusal::NoSuchCompany)?;
        let purse = self.purse().ok_or(MoneyRefusal::NotInThisGame)?;
        let held = self.shares_of(company);
        let mut quote = Quote {
            deal,
            shares,
            price: 0,
            sum: 0,
            fee: 0,
            rate: 0.0,
            margin: false,
            left: 0,
        };
        if !buys {
            let most = match held > 0 {
                true => lot(held).min(held),
                false => self.most_to_short(&one, held)?,
            };
            if shares < 1 || shares % LOT != 0 || shares > most {
                return Err(MoneyRefusal::BadLot { most });
            }
            if held <= 0 {
                let asked = one.books.price_after(&one.market, 0) * shares;
                let power = self.purchasing_power().unwrap_or(purse.cash);
                if asked > power {
                    return Err(MoneyRefusal::PlayerShort(Shortfall {
                        cost: asked,
                        cash: power,
                    }));
                }
            }
            quote.price = one.books.price_after(&one.market, -shares);
            quote.sum = quote.price * shares;
            quote.fee = quote.sum - dealing::brought(shares, quote.price);
            quote.left = purse.cash + quote.sum - quote.fee;
            return Ok(quote);
        }
        if one.public < LOT {
            return Err(MoneyRefusal::NonePublic);
        }
        let most = lot(held).min(one.public / LOT * LOT);
        if shares < 1 || shares % LOT != 0 || shares > most {
            return Err(MoneyRefusal::BadLot { most });
        }
        let asked = one.books.price_after(&one.market, 0) * shares;
        let power = self.purchasing_power().unwrap_or(purse.cash);
        let short = |cash| Shortfall { cost: asked, cash };
        // What is short can always be bought back (`0x00476ff0`).
        if held > -shares && asked > purse.cash.min(power) {
            if bars.margin {
                return Err(MoneyRefusal::MarginBarred(short(purse.cash)));
            }
            if asked > power {
                return Err(MoneyRefusal::PlayerShort(short(power)));
            }
            quote.margin = true;
        }
        quote.price = one.books.price_after(&one.market, shares);
        quote.sum = quote.price * shares;
        quote.fee = dealing::paid(shares, quote.price) - quote.sum;
        quote.left = purse.cash - quote.sum - quote.fee;
        Ok(quote)
    }

    /// The most shares at once that somebody can sell short who has none, or is short already
    /// (`0x00476c40`).
    fn most_to_short(&self, one: &Listed, held: i64) -> Result<i64, MoneyRefusal> {
        if !self.sells_short_by_its_rules() {
            return Err(MoneyRefusal::NoneHeld);
        }
        if self.bars().unwrap_or_default().margin {
            return Err(MoneyRefusal::ShortBarred);
        }
        if one.books.price_after(&one.market, 0) < dealing::LEAST_SHORT {
            let least = dealing::LEAST_SHORT;
            return Err(MoneyRefusal::ShortTooCheap { least });
        }
        let room = (one.room(true) - 1).div_euclid(LOT) * LOT;
        match room >= LOT {
            true => Ok(lot(held.abs()).min(room)),
            false => Err(MoneyRefusal::ShortFull),
        }
    }

    /// How many shares of a company the player's next purchase is of: as many at once as
    /// the original gives, or fewer where the money does not do for it.
    pub fn lot_to_buy_of(&self, company: u32) -> i64 {
        let most = lot(self.shares_of(company));
        let lots = (1..=most / LOT).rev().map(|count| count * LOT);
        let able = |shares: &i64| {
            let shares = *shares;
            self.quote(Deal::BuySharesOf { company, shares }).is_ok()
        };
        lots.into_iter().find(able).unwrap_or(LOT)
    }

    /// The same of a sale.
    pub fn lot_to_sell_of(&self, company: u32) -> i64 {
        let held = self.shares_of(company);
        if held > 0 {
            return lot(held).min(held);
        }
        let lots = (1..=lot(held.abs()) / LOT).rev().map(|count| count * LOT);
        let able = |shares: &i64| {
            let shares = *shares;
            self.quote(Deal::SellSharesOf { company, shares }).is_ok()
        };
        lots.into_iter().find(able).unwrap_or(LOT)
    }

    /// Buys or sells shares of another company for the player, as a quote has it.
    pub(super) fn deal_in_shares(&mut self, company: u32, quote: &Quote, buys: bool) {
        let shares = if buys { quote.shares } else { -quote.shares };
        self.move_price(company, shares);
        if let Some(rivals) = &mut self.rivals {
            rivals.stakes.add(YOU, company, shares);
            rivals.count_holders();
        }
        self.add_cash(YOU, quote.left - self.purse().map_or(0, |purse| purse.cash));
        self.check_margin();
        self.brokers_look();
    }

    /// What the brokers of all do after each deal of anybody (`0x00433850`), from the rules on
    /// that know of selling short: those whom no person plays pay back at once what nothing
    /// secures, and whoever is short buys back where the public has too few shares left.
    fn brokers_look(&mut self) {
        if !self.sells_short_by_its_rules() {
            return;
        }
        for player in self.players_who_deal() {
            self.sell_what_is_borrowed(player);
        }
        self.squeeze();
    }

    /// Buys back by the thousand what is short of a company of whose shares the public has
    /// not twice as many (`0x004771e0`), player by player.
    fn squeeze(&mut self) {
        let Some(rivals) = &self.rivals else {
            return;
        };
        let all = rivals.stakes.0.iter();
        let short: Vec<_> = all.filter(|(_, shares)| **shares < 0).collect();
        let short: Vec<(i32, u32)> = short.into_iter().map(|(whose, _)| *whose).collect();
        for (player, company) in short {
            let mut shares = 0;
            loop {
                let held = self.stake_of(player, company);
                let full = self.listed(company).is_some_and(|one| one.room(true) < 0);
                if held >= 0 || !full {
                    break;
                }
                shares += self.buy_back_a_lot(player, company, held);
            }
            if shares > 0 && player == YOU {
                self.tell_money(MoneyNews::Squeezed { company, shares });
            } else if let Some(rivals) = &mut self.rivals {
                rivals.brokers[1] += shares;
            }
        }
        if let Some(rivals) = &mut self.rivals {
            rivals.count_holders();
        }
    }

    fn stake_of(&self, player: i32, company: u32) -> i64 {
        let rivals = self.rivals.as_ref();
        rivals.map_or(0, |rivals| rivals.stakes.of(player, company))
    }

    /// Buys back a thousand shares for somebody who is short, whatever they have. How many.
    fn buy_back_a_lot(&mut self, player: i32, company: u32, held: i64) -> i64 {
        let shares = (-held).min(LOT);
        let price = self.move_price(company, shares);
        if let Some(rivals) = &mut self.rivals {
            rivals.stakes.add(player, company, shares);
        }
        self.add_cash(player, -dealing::paid(shares, price));
        shares
    }

    // ---- whose cash and shares ---------------------------------------------

    /// The company a player runs, and how many shares they have of it.
    fn own_shares(&self, player: i32) -> Option<(u32, i64)> {
        let rivals = self.rivals.as_ref()?;
        if player == YOU {
            let lost = self.company_lost() == Some(crate::money::Loss::WoundUp);
            let own = self.purse().filter(|_| !lost)?;
            return Some((rivals.own() as u32, own.shares));
        }
        let one = rivals.run_by(player)?;
        let one = &rivals.all[one];
        Some((one.id, one.purse()?.shares))
    }

    fn cash_of(&self, player: i32) -> i64 {
        if player == YOU {
            return self.purse().map_or(0, |purse| purse.cash);
        }
        let Some(rivals) = &self.rivals else {
            return 0;
        };
        let runs = rivals.run_by(player);
        match runs.and_then(|index| rivals.all[index].purse()) {
            Some(purse) => purse.cash,
            None => {
                let lone = rivals.lone.iter().find(|one| one.id == player);
                lone.map_or(0, |one| one.cash)
            }
        }
    }

    /// Gives a player cash, or takes it.
    pub(super) fn add_cash(&mut self, player: i32, sum: i64) {
        if let Some(purse) = self.purse_of(player) {
            purse.cash += sum;
            return;
        }
        let lone = self.rivals.iter_mut().flat_map(|all| &mut all.lone);
        if let Some(one) = lone.into_iter().find(|one| one.id == player) {
            one.cash += sum;
        }
    }

    /// The purse of the player, or of a chairman.
    fn purse_of(&mut self, player: i32) -> Option<&mut Purse> {
        if player == YOU {
            return self.money.as_mut().map(|money| money.purse_mut());
        }
        let rivals = self.rivals.as_mut()?;
        let index = rivals.run_by(player)?;
        let money = rivals.all[index].seat.money.as_mut()?;
        Some(money.purse_mut())
    }

    /// Lets so many shares of a company be bought, or sold where it is less than nothing.
    /// The price of one then.
    fn move_price(&mut self, company: u32, shares: i64) -> i64 {
        let Some(mut one) = self.listed(company) else {
            return 0;
        };
        one.books.trade(&one.market, shares);
        let price = one.books.share_price as i64;
        self.keep_price(company, &one.books);
        price
    }

    /// Writes what trades did to a price to the company's own books.
    fn keep_price(&mut self, company: u32, books: &Finance) {
        let own = self.own_number() == company;
        let money = match own {
            true => self.money.as_mut(),
            false => {
                let rivals = self.rivals.as_mut();
                rivals.and_then(|rivals| {
                    let index = rivals.place(company as i32)?;
                    rivals.all[index].seat.money.as_mut()
                })
            }
        };
        if let Some(money) = money {
            let kept = money.books_mut();
            (kept.trade_pressure, kept.share_price) = (books.trade_pressure, books.share_price);
        }
    }

    // ---- by the month and by the year ----------------------------------------

    /// Pays a dividend of so much a share to all who hold shares of a company they do not
    /// run.
    pub(in crate::session) fn pay_holders(&mut self, company: u32, share: f64) {
        if share <= 0.0 {
            return;
        }
        let rivals = self.rivals.as_ref();
        let holders = rivals.map_or_else(Vec::new, |all| all.stakes.who_has(company));
        for (player, shares) in holders {
            self.add_cash(player, (shares as f64 * share) as i64);
        }
    }

    /// There are so many shares of a company for one now.
    pub(in crate::session) fn split_stakes(&mut self, company: u32, into: i64) {
        let Some(rivals) = self.rivals.as_mut().filter(|_| into > 1) else {
            return;
        };
        for ((_, of), shares) in &mut rivals.stakes.0 {
            if *of == company {
                *shares *= into;
            }
        }
        rivals.count_holders();
    }

    /// The broker looks at what the player borrowed against all their shares
    /// (`0x004771e0`): asks for it by the end of the next month, and then sells.
    pub(in crate::session) fn check_the_players_margin(&mut self) {
        let Some(purse) = self.purse() else {
            return;
        };
        let (called, month) = (purse.called, self.month());
        let own = self.own_shares(YOU).map_or(0, |(_, shares)| shares);
        let holds = own > 0 || !self.stakes().is_empty();
        let short = self.power_of(YOU);
        if short >= 0 || !holds {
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
                let company = self.own_number();
                let sold = self.sell_what_is_borrowed(YOU);
                self.set_called(None);
                for (of, shares) in sold {
                    self.tell_money(match (of == company, shares < 0) {
                        (true, _) => MoneyNews::SoldByBroker { shares },
                        (_, false) => MoneyNews::SoldOthersByBroker {
                            company: of,
                            shares,
                        },
                        (_, true) => MoneyNews::BoughtBackByBroker {
                            company: of,
                            shares: -shares,
                        },
                    });
                }
            }
        }
    }

    /// What a player can spend on shares.
    fn power_of(&self, player: i32) -> i64 {
        let own = self.own_shares(player).and_then(|(company, shares)| {
            let one = self.listed(company)?;
            Some(shares * one.books.price_after(&one.market, 0))
        });
        let worth = self.stakes_by_worth(player);
        let short: i64 = worth.iter().filter(|worth| **worth < 0).sum();
        let stock = own.unwrap_or(0) + worth.iter().sum::<i64>();
        self.cash_of(player) + stock / 2 + short
    }

    /// Sells a player's shares by the thousand, and buys back what they are short of, until
    /// nothing is owed that the rest does not secure: company by company, their own last. Of
    /// which how many, less than nothing for what was bought back.
    fn sell_what_is_borrowed(&mut self, player: i32) -> Vec<(u32, i64)> {
        let mut sold: BTreeMap<u32, i64> = BTreeMap::new();
        while self.power_of(player) < 0 {
            let stake = self.rivals.as_ref().and_then(|rivals| {
                let mut held = rivals.stakes.held_by(player);
                held.next()
            });
            let own = || self.own_shares(player).filter(|(_, shares)| *shares > 0);
            let Some((company, held)) = stake.or_else(own) else {
                break;
            };
            if held < 0 {
                *sold.entry(company).or_default() -= self.buy_back_a_lot(player, company, held);
                continue;
            }
            let shares = held.min(LOT);
            let price = self.move_price(company, -shares);
            match stake {
                Some(_) => {
                    if let Some(rivals) = &mut self.rivals {
                        rivals.stakes.add(player, company, -shares);
                    }
                }
                None => {
                    if let Some(purse) = self.purse_of(player) {
                        purse.shares -= shares;
                    }
                }
            }
            self.add_cash(player, dealing::brought(shares, price));
            *sold.entry(company).or_default() += shares;
        }
        if let Some(rivals) = &mut self.rivals {
            rivals.count_holders();
            if player != YOU {
                rivals.brokers[0] += sold.values().map(|shares| shares.abs()).sum::<i64>();
            }
        }
        sold.into_iter().collect()
    }

    /// Lets the players no person plays buy and sell shares, as a month has begun: those who
    /// run a company, and those who found no room for one (`0x004073a0`). Before it the
    /// broker sells what they borrowed too much for, without asking.
    pub(super) fn players_deal(&mut self) {
        let Some(rivals) = &self.rivals else {
            return;
        };
        let start = Arc::clone(&rivals.start);
        let mut players = self.players_who_deal();
        for player in &players {
            self.sell_what_is_borrowed(*player);
        }
        let bars = self.bars().unwrap_or_default();
        if bars.trading {
            return;
        }
        let waits = |player: &i32| {
            let lone = self.rivals.iter().flat_map(|all| &all.lone);
            let mut lone = lone.filter(|one| one.id == *player);
            lone.any(|one| !one.plans.gave_up)
        };
        players.retain(|player| !waits(player));
        let companies = self.companies_listed().into_iter();
        let mut tickers: Vec<Ticker> = companies
            .filter_map(|id| self.listed(id))
            .map(Ticker::of)
            .collect();
        for player in players {
            let known = start.map.players.iter();
            let known = known.into_iter().find(|one| one.id as i32 == player);
            let taste = Taste::of(known.map_or(0, |one| one.character));
            self.deal_for(player, taste, bars.margin, &mut tickers);
        }
        for one in tickers.iter().filter(|one| one.traded) {
            self.keep_price(one.listed.id, &one.listed.books);
        }
        if let Some(rivals) = &mut self.rivals {
            rivals.count_holders();
        }
        self.brokers_look();
    }

    /// The players no person plays, by their numbers.
    fn players_who_deal(&self) -> Vec<i32> {
        let Some(rivals) = &self.rivals else {
            return Vec::new();
        };
        let run = rivals.all.iter().filter(|one| one.ended.is_none());
        let run = run.filter_map(|one| one.chairman.as_ref().map(|(id, _)| *id));
        let mut players: Vec<i32> = rivals.lone.iter().map(|one| one.id).chain(run).collect();
        players.sort_unstable();
        players
    }

    fn deal_for(&mut self, player: i32, taste: Taste, no_credit: bool, tickers: &mut [Ticker]) {
        let runs = self.own_shares(player);
        let mut cash = self.cash_of(player);
        let shorts = self.sells_short_by_its_rules();
        let held = |id: u32| match runs {
            Some((own, shares)) if own == id => shares,
            _ => {
                let rivals = self.rivals.as_ref();
                rivals.map_or(0, |rivals| rivals.stakes.of(player, id))
            }
        };
        let before: Vec<i64> = tickers.iter().map(|one| held(one.listed.id)).collect();
        let mut held = before.clone();
        for _ in 0..dealing::MOST_DEALS {
            let stocks: Vec<Stock> = (tickers.iter().zip(&held))
                .map(|(one, held)| Stock {
                    worth: one.worth,
                    price: one.prices[0],
                    bought: one.prices[1],
                    sold: one.prices[2],
                    public: one.listed.public,
                    held: *held,
                    room: if shorts { one.listed.room(false) } else { 0 },
                    own: runs.is_some_and(|(own, _)| own == one.listed.id),
                })
                .collect();
            let means = Means {
                cash,
                stock: stocks.iter().map(|one| one.held * one.price).sum(),
                short: (stocks.iter().map(|one| one.held.min(0) * one.price)).sum(),
                runs: runs.is_some(),
                no_credit,
            };
            match dealing::best_deal(taste, means, &stocks) {
                None => break,
                Some(Trade::Buy(index)) => {
                    let price = tickers[index].trade(LOT, held[index]);
                    cash -= dealing::paid(LOT, price);
                    held[index] += LOT;
                }
                Some(Trade::Sell(index)) => {
                    let price = tickers[index].trade(-LOT, held[index]);
                    cash += dealing::brought(LOT, price);
                    held[index] -= LOT;
                }
            }
        }
        self.add_cash(player, cash - self.cash_of(player));
        for ((one, before), now) in tickers.iter().zip(before).zip(held) {
            let (id, change) = (one.listed.id, now - before);
            if change == 0 {
                continue;
            }
            match runs {
                Some((own, _)) if own == id => {
                    if let Some(purse) = self.purse_of(player) {
                        purse.shares += change;
                    }
                }
                _ => {
                    if let Some(rivals) = &mut self.rivals {
                        rivals.stakes.add(player, id, change);
                    }
                }
            }
        }
    }

    /// Whether somebody can sell shares they do not have in this game.
    pub fn can_sell_short(&self) -> bool {
        self.deals_in_others()
            && self.sells_short_by_its_rules()
            && !self.bars().unwrap_or_default().margin
    }

    /// The dealings of those whom no person plays, for the study of a game.
    pub fn dealings(&self) -> ShareDeals {
        let Some(rivals) = &self.rivals else {
            return ShareDeals::default();
        };
        let short = rivals.stakes.0.iter().filter(|(_, shares)| **shares < 0);
        let players = self.players_who_deal().into_iter();
        ShareDeals {
            short: short.map(|(of, shares)| (*of, -shares)).collect(),
            worth: players
                .filter_map(|one| {
                    Some((one, self.of_player(rivals, one, Measure::PlayerNetWorth)?))
                })
                .collect(),
            by_brokers: rivals.brokers[0],
            squeezed: rivals.brokers[1],
        }
    }

    /// How many shares of a company were sold short, by all together.
    pub fn sold_short(&self, company: u32) -> i64 {
        let rivals = self.rivals.as_ref();
        rivals.map_or(0, |rivals| rivals.stakes.short_of(company))
    }

    /// The largest holders of a company that are players, by their names, those with most
    /// first, and the shares nobody of them has.
    pub fn holders_of(&self, company: u32) -> (Vec<(String, i64)>, i64) {
        let (held, public) = self.players_with(company);
        let names = held.into_iter().filter_map(|(player, shares)| {
            let rivals = self.rivals.as_ref()?;
            Some((rivals.name_of(player.unwrap_or(YOU)), shares))
        });
        (names.collect(), public)
    }

    /// The character that the map gives the player's own seat, nought where it gives none.
    pub fn own_character(&self) -> Option<u8> {
        let seats = self.rivals.as_ref()?.start.map.players.iter();
        let mut own = seats.filter(|one| one.id as i32 == YOU);
        own.next().map(|one| one.character)
    }

    /// The same by the players' numbers, `None` for the one who plays.
    pub fn players_with(&self, company: u32) -> (Vec<(Option<i32>, i64)>, i64) {
        let (Some(rivals), Some(one)) = (&self.rivals, self.listed(company)) else {
            return (Vec::new(), 0);
        };
        let mut held: Vec<(i32, i64)> = rivals.stakes.holders(company).collect();
        held.retain(|(_, shares)| *shares > 0);
        let runs = self.chairman_of(company as i32).map(|party| party.id);
        let own = runs.and_then(|player| Some((player, self.own_shares(player)?.1)));
        held.extend(own.filter(|(_, shares)| *shares > 0));
        held.sort_by_key(|(player, shares)| (-shares, *player));
        let held = held.into_iter();
        let held = held.map(|(player, shares)| (Some(player).filter(|one| *one != YOU), shares));
        (held.collect(), one.public)
    }
}

impl Rivals {
    /// The company a player no person plays runs, by its place in the list.
    pub(super) fn run_by(&self, player: i32) -> Option<usize> {
        let runs = |one: &Rival| one.ended.is_none() && one.whose().player == player;
        self.all.iter().position(|one| player != 0 && runs(one))
    }

    /// A player's name: the player's own is "You".
    pub(super) fn name_of(&self, player: i32) -> String {
        let known = self.start.map.players.iter();
        let known = known.into_iter().find(|one| one.id as i32 == player);
        known.map_or_else(|| "You".to_string(), |one| one.name.clone())
    }

    /// Lets each company know how many of its shares players hold who do not run it.
    pub(in crate::session) fn count_holders(&mut self) {
        for one in &mut self.all {
            let held = self.stakes.all_in(one.id);
            if let Some(guest) = &mut one.guest {
                guest.held = held;
            }
        }
    }
}
