//! How the scripted player buys other companies (#433), by one declared rule that knows
//! nothing of a single scenario:
//!
//! - **Which:** where the goal asks that no other company is left, every one of them, the
//!   cheapest first. Else one whose profit of last year is 15 % of what buying it comes to:
//!   the offer and its debt, less its cash. That is a little more than a new line has to bring.
//! - **At what price:** the lowest that carries the vote with the player's own shares and the
//!   least the public is likely to give. Every other player is taken to be against it. Where
//!   none is high enough, no offer, unless the goal asks for it and chance could carry it.
//! - **With what:** cash. Where the goal asks for it also with bonds, if so many are given
//!   that they pay for the rest at once; and with less than twice as much as is there the
//!   money is kept for it. While the goal asks for it the player's own money goes into shares
//!   of the cheapest company first, whose votes are theirs then.
//! - **Then** its stations and trains are the player's, by the rules for a railway that is
//!   taken over.
//!
//! It buys no shares to gain by them, and nothing of a company that was wound up.

use engine::money::Deal;
use engine::session::Outlook;
use rt3_kit::companies::BOND;

use super::{Area, Player};
use crate::goal::{Goal, Want, What};

/// What a company should earn in a year of what buying it comes to.
const PAYS: f64 = 0.15;
/// How many years have to be left for one that is bought to earn by.
const YEARS: f64 = 4.0;

/// An offer that would be made.
#[derive(Debug, Clone)]
struct Target {
    company: u32,
    name: String,
    price: i64,
    /// What all its shares cost, and what buying it comes to in the end.
    sum: f64,
    net: f64,
    /// Whether it is likely to be taken.
    sure: bool,
}

impl Player {
    /// Whether the goal asks that no other company is left, and it is not so yet.
    fn wants_to_be_alone(&self, goal: &Goal) -> bool {
        let asks = |want: &Want| want.what == What::Alone && !want.done;
        goal.wants.iter().any(asks)
    }

    /// The lowest offer that should carry a vote.
    fn offer_for(&self, company: u32, name: &str) -> Option<Target> {
        let session = &self.session;
        let bounds = session.outlook(company, 1)?;
        let carries = |price: i64, public: fn(&Outlook) -> i64| {
            let outlook = session.outlook(company, price);
            outlook.is_some_and(|one| (one.yours + public(&one)) * 2 > one.shares)
        };
        let prices = || bounds.least..=bounds.most;
        let sure = prices().find(|price| carries(*price, |one| one.likely[0]));
        let price = match sure {
            Some(price) => price,
            None => prices()
                .next_back()
                .filter(|price| carries(*price, |one| one.likely[1]))?,
        };
        let sum = (price * bounds.shares) as f64;
        Some(Target {
            company,
            name: name.to_string(),
            price,
            sum,
            net: sum - bounds.cash as f64 + bounds.debt as f64,
            sure: sure.is_some(),
        })
    }

    /// Buys the companies the rule says. How many dollars are to be kept for one.
    pub(super) fn buy_companies(&mut self, goal: &Goal, left: f64) -> f64 {
        let barred = self.session.bars().is_none_or(|bars| bars.merging);
        if barred || !self.session.deals_in_others() {
            return 0.0;
        }
        let alone = self.wants_to_be_alone(goal);
        // An offer that comes to nothing keeps the next one away for a year.
        if self.session.cools_for().is_some() || (!alone && left < YEARS) {
            return 0.0;
        }
        let rivals = self.session.rivals().into_iter();
        let mut found: Vec<Target> = rivals
            .filter(|one| one.ended.is_none())
            .filter_map(|one| {
                let target = self.offer_for(one.id, one.name)?;
                let earned = one.books.profit(1).unwrap_or(0.0);
                let pays = target.sure && earned > PAYS * target.net.max(1.0);
                (alone || pays).then_some(target)
            })
            .collect();
        found.sort_by(|a, b| a.net.total_cmp(&b.net).then(a.company.cmp(&b.company)));
        let Some(first) = found.first().cloned() else {
            return 0.0;
        };
        if alone {
            self.borrow_for(first.sum);
        }
        let affordable = found.into_iter().find(|one| one.sum <= self.spare());
        match affordable {
            Some(target) => {
                self.offer(&target);
                0.0
            }
            None if alone && first.sum < 2.0 * self.spare() => first.sum,
            None => 0.0,
        }
    }

    /// Takes as many bonds as pay for something at once, or none.
    fn borrow_for(&mut self, sum: f64) {
        let missing = sum - self.spare();
        if missing <= 0.0 || self.leaves(Area::Money) {
            return;
        }
        let each = f64::from(BOND) * 0.98;
        let bonds = (missing / each).ceil() as usize;
        // Tried on a copy: the credit falls with each.
        let mut tried = self.session.clone();
        let order = || engine::session::SessionOrder::Deal(Deal::IssueBond);
        if !(0..bonds).all(|_| tried.apply(order()).is_ok()) {
            return;
        }
        for _ in 0..bonds {
            self.deal(Deal::IssueBond);
        }
        self.note(format!("borrowed ${}K to buy a company", bonds * 500));
    }

    fn offer(&mut self, target: &Target) {
        let Target { company, price, .. } = *target;
        // Said before the vote: what comes of it nobody knows who is asked whether to offer.
        let words = format!("Offer ${price} a share for {}", target.name);
        self.beside.offered = Some((words, target.sum));
        if !self.deal(Deal::OfferMerger { company, price }) {
            return;
        }
        let carried = self.session.last_vote().is_some_and(|vote| vote.carried);
        let sum = target.sum / 1_000.0;
        self.note(match carried {
            true => format!("bought {} for ${sum:.0}K, ${price} a share", target.name),
            false => format!("offered ${price} a share for {}, in vain", target.name),
        });
        if carried {
            self.take_over_trains();
        }
    }

    /// Puts the player's own cash into shares of the cheapest company, where all of them have
    /// to be bought: the votes of these are theirs.
    pub(super) fn buy_votes(&mut self, goal: &Goal) {
        if !self.wants_to_be_alone(goal) || !self.session.deals_in_others() {
            return;
        }
        let rivals = self.session.rivals().into_iter();
        let rivals = rivals.filter(|one| one.ended.is_none());
        let worth =
            |one: &engine::session::RivalView| one.share_price * i64::from(one.books.shares);
        let Some(company) = rivals
            .min_by_key(|one| (worth(one), one.id))
            .map(|one| one.id)
        else {
            return;
        };
        for _ in 0..super::bank::LOTS_A_MONTH {
            let shares = self.session.lot_to_buy_of(company);
            let buy = Deal::BuySharesOf { company, shares };
            let quote = self.session.quote(buy);
            let paid = quote.is_ok_and(|quote| !quote.margin && quote.left >= 0);
            if !paid || !self.deal(buy) {
                break;
            }
        }
    }
}
