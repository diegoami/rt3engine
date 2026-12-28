//! How the player's company buys another (#433, `docs/evidence/mergers-v1.md`): the offer,
//! the vote of those who hold its shares, and the railway that is the player's from then on.
//!
//! All of the other company's goes into the player's: its track after theirs
//! ([`crate::track`], `merged.rs`), its stations with the numbers they had, its trains with
//! the next numbers of the player's, its cash, bonds and rights. The other company is ended
//! then, as one that was wound up is. What is left of one of those can be bought too, without
//! a vote and for a part of what it stands at in the books.

use super::*;
use crate::money::{Deal, MoneyRefusal, Quote};
use crate::prices::Shortfall;
use crate::session::fleet::Fleet;
use rt3_kit::companies::{carries, Bond, SALVAGE};

/// The votes' own stream of random numbers.
pub(super) const DRAWS: u64 = 0x766f_7465_7300_0433;
/// How many months an offer that was voted down keeps the next one away (`0x004ec640`).
const COOLS: u32 = 12;

/// How a vote on a merger went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Vote {
    pub company: u32,
    /// The company's name, which it has no more once it is bought.
    pub name: String,
    /// Whether it was on the player as its chairman; there is no price then.
    pub chair: bool,
    pub price: i64,
    /// All its shares, and those that were for it. It takes more than half.
    pub shares: i64,
    pub votes: i64,
    /// The public's shares, and how many of those were for it.
    pub public: [i64; 2],
    /// The players who hold some: who, how many, and whether they were for it.
    pub players: Vec<(String, i64, bool)>,
    pub carried: bool,
}

/// What can be said of an offer before it is made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outlook {
    /// What can be offered a share.
    pub least: i64,
    pub most: i64,
    pub shares: i64,
    /// The player's own shares, which are for it.
    pub yours: i64,
    pub public: i64,
    /// How many of the public's shares are for it, at least and at most.
    pub likely: [i64; 2],
    /// What the company has and owes, all of which comes with it.
    pub cash: i64,
    pub debt: i64,
}

/// All that a company hands over.
struct Handed {
    line: HandedLine,
    aside: Aside,
    fleet: Option<Fleet>,
    access: Vec<bool>,
    cash: f64,
    bonds: Vec<Bond>,
    industries: std::collections::BTreeMap<usize, f64>,
}

/// A railway that goes from one company to another, or a part of one.
#[derive(Default)]
pub(in crate::session) struct HandedLine {
    pub kept: Kept,
    pub network: Network,
    pub stations: Vec<BuiltStation>,
    /// Its buildings, those of the map with their places in the list that `kept` goes by.
    pub railway: Railway,
}

impl Session {
    /// What a deal with another company comes to, or why it is refused.
    pub(in crate::session) fn quote_with_others(&self, deal: Deal) -> Result<Quote, MoneyRefusal> {
        if !self.deals_in_others() {
            return Err(MoneyRefusal::NotInThisGame);
        }
        let nothing = MoneyRefusal::NotInThisGame;
        let cash = self.player.cash;
        let mut quote = Quote {
            deal,
            shares: 0,
            price: 0,
            sum: 0,
            fee: 0,
            rate: 0.0,
            margin: false,
            left: 0,
        };
        match deal {
            Deal::OfferMerger { company, price } => {
                if self.bars().unwrap_or_default().merging {
                    return Err(MoneyRefusal::Barred);
                }
                if self.company_lost().is_some() {
                    return Err(MoneyRefusal::NoCompany);
                }
                let one = self.offered(company).ok_or(MoneyRefusal::NoSuchCompany)?;
                if let Some(months) = self.cools_for() {
                    return Err(MoneyRefusal::CoolingOff { months });
                }
                if !(one.least..=one.most).contains(&price) {
                    let (least, most) = (one.least, one.most);
                    return Err(MoneyRefusal::OfferOutOfRange { least, most });
                }
                (quote.shares, quote.price) = (one.shares, price);
                quote.sum = one.shares * price;
            }
            Deal::BuyRailway { company } => {
                if self.company_lost().is_some() {
                    return Err(MoneyRefusal::NoCompany);
                }
                let left = self.price_of_what_is_left(company);
                quote.sum = left.ok_or(MoneyRefusal::NoSuchCompany)?;
            }
            Deal::BuySharesOf { .. } | Deal::SellSharesOf { .. } => return self.quote_shares(deal),
            Deal::TakeOver { company } => return self.quote_the_chair(company),
            _ => return Err(nothing),
        }
        if quote.sum as f64 > cash {
            return Err(MoneyRefusal::CompanyShort(Shortfall {
                cost: quote.sum,
                cash: cash.floor() as i64,
            }));
        }
        quote.left = (cash - quote.sum as f64) as i64;
        Ok(quote)
    }

    /// Makes a deal with another company that a quote allows. `false` for a deal of another
    /// kind.
    pub(in crate::session) fn deal_with_others(&mut self, deal: Deal, quote: &Quote) -> bool {
        match deal {
            Deal::BuySharesOf { company, .. } => self.deal_in_shares(company, quote, true),
            Deal::SellSharesOf { company, .. } => self.deal_in_shares(company, quote, false),
            Deal::OfferMerger { company, price } => self.put_to_the_vote(company, price),
            Deal::BuyRailway { company } => self.buy_what_is_left(company, quote.sum),
            Deal::TakeOver { company } => self.vote_on_the_chair(company),
            _ => return false,
        }
        true
    }

    /// How many months no offer can be made yet because one was voted down.
    pub fn cools_for(&self) -> Option<u32> {
        let refused = self.rivals.as_ref()?.refused?;
        let left = (refused + COOLS).saturating_sub(self.month());
        (left > 0).then_some(left)
    }

    /// What there is to offer for, whatever is asked.
    fn offered(&self, company: u32) -> Option<Outlook> {
        let rivals = self.rivals.as_ref()?;
        let one = &rivals.all[rivals.place(company as i32)?];
        let (books, market) = (one.books()?, self.market_for(one)?);
        let price = books.price_after(&market, 0).max(1);
        let shares = i64::from(books.shares);
        let own = one.purse().map_or(0, |purse| purse.shares);
        let held: i64 = rivals.stakes.all_in(company);
        Some(Outlook {
            least: price,
            most: price * 2,
            shares,
            yours: self.shares_of(company),
            public: shares - own - held,
            likely: [0; 2],
            cash: books.cash() as i64,
            debt: books.debt() as i64,
        })
    }

    /// What can be said of an offer of so much a share for a company: who is sure to be for
    /// it, and how the public takes it.
    pub fn outlook(&self, company: u32, price: i64) -> Option<Outlook> {
        let mut one = self.offered(company)?;
        let mood = self.mood_for(company, price)?;
        one.likely = [-10, 10].map(|draw| mood.drawn(draw).votes_of(one.public));
        Some(one)
    }

    fn mood_for(&self, company: u32, price: i64) -> Option<rt3_kit::companies::Mood> {
        let rivals = self.rivals.as_ref()?;
        let one = &rivals.all[rivals.place(company as i32)?];
        let (books, market) = (one.books()?, self.market_for(one)?);
        let earned = self.books()?.mean_return(&self.money_market()?);
        let premium = self.dearness("merger-premium");
        Some(books.mood_for(&market, price, premium, earned))
    }

    /// The votes there were on offers of the player's, the first one first. A view: it
    /// follows from the orders.
    pub fn votes(&self) -> &[Vote] {
        self.rivals.as_ref().map_or(&[], |rivals| &rivals.held)
    }

    pub fn last_vote(&self) -> Option<&Vote> {
        self.votes().last()
    }

    /// Lets the holders of a company's shares vote on an offer (`0x004ebd10`): the public
    /// first makes up its mind, then each player, and more than half of all shares decide.
    fn put_to_the_vote(&mut self, company: u32, price: i64) {
        let (Some(one), Some(mood)) = (self.offered(company), self.mood_for(company, price)) else {
            return;
        };
        let chairman = self.chairman_of(company as i32).map(|party| party.id);
        let month = self.month();
        let Some(rivals) = &mut self.rivals else {
            return;
        };
        let Some(index) = rivals.place(company as i32) else {
            return;
        };
        let mood = mood.drawn(rivals.votes.between(-10, 10));
        let mut held: Vec<(i32, i64)> = rivals.stakes.who_has(company);
        // Who is short has no vote.
        held.retain(|(_, shares)| *shares > 0);
        let own = rivals.all[index].purse().map_or(0, |purse| purse.shares);
        held.extend(chairman.filter(|_| own > 0).map(|player| (player, own)));
        held.sort_unstable();
        let mut players = Vec::with_capacity(held.len());
        for (player, shares) in held {
            // The player who offers it is for it.
            let agrees = player == super::super::PLAYER.id || {
                let draws = [rivals.votes.between(-20, 20), rivals.votes.between(0, 100)];
                mood.persuades(Some(player) == chairman, draws)
            };
            players.push((rivals.name_of(player), shares, agrees));
        }
        let public = mood.votes_of(one.public);
        let of_players = players.iter().filter(|one| one.2).map(|one| one.1);
        let votes = public + of_players.sum::<i64>();
        let carried = carries(votes, one.shares);
        rivals.held.push(Vote {
            company,
            name: rivals.all[index].name.clone(),
            chair: false,
            price,
            shares: one.shares,
            votes,
            public: [one.public, public],
            players,
            carried,
        });
        let vote = rivals.held.len() - 1;
        if !carried {
            rivals.refused = Some(month);
        }
        self.tell_company(CompanyNews::Voted {
            company,
            price,
            carried,
            vote,
        });
        if carried {
            self.merge_with(index, price);
        }
    }

    /// Pays the shareholders of a company and takes it over (`0x00427e20`).
    fn merge_with(&mut self, index: usize, price: i64) {
        let Some(rivals) = &mut self.rivals else {
            return;
        };
        let company = rivals.all[index].id;
        let holders = rivals.stakes.forget(company);
        let mut shares = 0;
        if let Some(money) = &mut rivals.all[index].seat.money {
            shares = i64::from(money.books().shares);
            let purse = money.purse_mut();
            purse.cash += purse.shares * price;
            purse.shares = 0;
        }
        for (player, held) in holders {
            self.add_cash(player, held * price);
        }
        self.player.cash -= (shares * price) as f64;
        self.take_a_railway(index, 1.0);
        if let Some(date) = self.date() {
            self.wind_up(index, date, End::Bought);
        }
    }

    /// Buys the track and the stations of a company that was wound up.
    fn buy_what_is_left(&mut self, company: u32, price: i64) {
        let rivals = self.rivals.as_ref();
        let index = rivals.and_then(|all| all.all.iter().position(|one| one.id == company));
        let Some(index) = index else {
            return;
        };
        self.player.cash -= price as f64;
        self.take_a_railway(index, SALVAGE);
        if let Some(rivals) = &mut self.rivals {
            rivals.all[index].bought = true;
        }
        self.tell_company(CompanyNews::Salvaged { company, price });
    }

    /// What is asked for the track and the stations of a company that was wound up; `None`
    /// for one that goes on and for one of which nothing stands.
    pub fn price_of_what_is_left(&self, company: u32) -> Option<i64> {
        let rivals = self.rivals.as_ref().filter(|all| all.start.deal())?;
        let one = rivals.all.iter().find(|one| one.id == company)?;
        one.ended?;
        if one.seat.network.paths().is_empty() && one.seat.stations.is_empty() {
            return None;
        }
        Some(((one.assets.track + one.assets.stations) * SALVAGE) as i64)
    }

    /// Puts all of another company's into the player's. Its track, stations and trains
    /// stand at such a part of what they did in its books. The trains of both run on.
    fn take_a_railway(&mut self, index: usize, part: f64) {
        let Some(mut rivals) = self.rivals.take() else {
            return;
        };
        // One that was wound up has track and stations to sell and nothing else.
        let goes_on = rivals.all[index].ended.is_none();
        let theirs = self.sit(&mut rivals.all[index], Session::hand_over);
        self.aside.join(&theirs.aside, part);
        self.join_line(theirs.line, part);
        if goes_on {
            self.player.cash += theirs.cash;
            for (works, paid) in theirs.industries {
                self.take_over(works, paid);
            }
            if let Some(money) = &mut self.money {
                money.books_mut().take_bonds(&theirs.bonds);
            }
        }
        if let Some(land) = &mut self.land {
            for (own, theirs) in land.access.iter_mut().zip(&theirs.access) {
                *own |= *theirs;
            }
        }
        let company = rivals.all[index].id;
        rivals.railways.retain(|one| one.company != company);
        rivals.changes += 1;
        self.rivals = Some(rivals);
        self.take_trains(theirs.fleet);
        self.count_track();
    }

    /// Puts a railway beside the company's own, which nothing joins to it yet. It stands at
    /// such a part of what it did in the other's books.
    pub(in crate::session) fn join_line(&mut self, theirs: HandedLine, part: f64) {
        let own = self.settle_books();
        let merged = self.network.with(&theirs.network, theirs.railway.company);
        // The buildings of the map are known by their place in one list.
        let mut railway = self.own_standing().cloned().unwrap_or_default();
        let shift = railway.buildings.len();
        railway.building_paid.resize(shift, 0.0);
        let mut paid = theirs.railway.building_paid.clone();
        paid.resize(theirs.railway.buildings.len(), 0.0);
        railway.building_paid.append(&mut paid);
        let ground = &mut self.live_site.footprints;
        for building in &theirs.railway.buildings {
            let station = theirs.stations.iter().find(|one| one.at == building.at);
            if let Some(station) = station {
                let prints = ground.iter_mut();
                for print in prints.filter(|print| print.slot == building.slot) {
                    print.slot = station.id;
                }
            }
        }
        let line = |(line, at): (usize, WorldPoint)| {
            let now = merged.from.iter().position(|one| *one == (1, line));
            (now.unwrap_or(0), at)
        };
        let buildings = theirs.railway.buildings.into_iter();
        railway.buildings.extend(buildings.map(|one| Building {
            on: one.on.map(line),
            ..one
        }));
        self.kept = Some(Box::new(own.with(theirs.kept, &merged.from, shift, part)));
        self.network = merged.network;
        self.cleared.clear();
        self.grown = Some(Arc::new(railway));
        for mut station in theirs.stations {
            station.label = self.free_label(&station.label);
            self.stations.push(station);
        }
    }

    /// A label that no station of the company has: the one asked for, or that with the next
    /// number.
    fn free_label(&self, label: &str) -> String {
        let taken = |label: &str| self.stations.iter().any(|one| one.label == label);
        if !taken(label) {
            return label.to_string();
        }
        let mut numbers = 2..;
        let next = numbers.find_map(|number| {
            let label = format!("{label} {number}");
            (!taken(&label)).then_some(label)
        });
        next.expect("one is free")
    }

    /// Everything the company whose place it is has, which has nothing then.
    fn hand_over(&mut self) -> Handed {
        let kept = self.settle_books();
        let industries = self.hand_over_industries();
        let railway = self.own_standing().cloned().unwrap_or_default();
        let network = std::mem::take(&mut self.network);
        let version = self.fleet.as_ref().map_or(0, Fleet::version);
        let handed = Handed {
            line: HandedLine {
                kept,
                network,
                stations: std::mem::take(&mut self.stations),
                railway,
            },
            aside: std::mem::take(&mut self.aside),
            fleet: self.fleet.replace(Fleet::of(version)),
            access: self
                .land
                .as_ref()
                .map_or_else(Vec::new, |land| land.access.clone()),
            cash: std::mem::take(&mut self.player.cash),
            industries,
            bonds: self.money.as_mut().map_or_else(Vec::new, |money| {
                std::mem::take(&mut money.books_mut().bonds)
            }),
        };
        self.cleared.clear();
        (self.kept, self.standing) = (None, None);
        self.know_ways();
        handed
    }
}
