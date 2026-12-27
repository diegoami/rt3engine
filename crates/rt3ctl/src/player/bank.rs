//! What the scripted player does with bonds, shares and its own money (#403), by one
//! declared rule that knows nothing of a single scenario:
//!
//! - **Borrow** one bond a month where the best line or train it cannot pay for would
//!   bring twice the bond's interest a year on what it costs, while the company's cash is
//!   not overdrawn and more than five years are left. After its first year only while last
//!   year's profit, before interest, is twice the interest on all bonds with that one (#411).
//! - **Repay** the dearest bond when nothing was found to build and three times its sum
//!   is there.
//! - **Dividend:** as the company was founded. Where the goal asks for the player's own
//!   worth, half of last year's profit, looked at each January; none while it saves for
//!   something else the goal asks (#411).
//! - **Its own money** goes into shares of the company, with cash alone: it never borrows
//!   for them. (Tried once: buying on margin all it could took *Texas Tea*'s player to $15M
//!   in three years and to a debt of $2M in six, as the broker sold and the price fell.)
//! - **Buy back** a block of shares a quarter with money no line wants, where the goal
//!   asks for the player's own worth.
//! - Where the goal asks for the company's cash and it is not there, neither of the last two
//!   takes any of it in the last five years.
//!
//! - **Bankruptcy** (#413): where the company is overdrawn, last year was a loss and the
//!   game lets it. What it owes the bank would only grow.
//!
//! - **For the goal's line** (in a game with towers and sheds): up to three bonds for its next
//!   hop once a year's profit is as much as the rest of the line should cost, and the price of
//!   the hop put by where the profit is as much as that.
//!
//! It issues no shares.

use engine::money::Deal;
use engine::session::SessionOrder;
use rt3_kit::companies::{Line, BOND};

use super::{best_investment, Player};
use crate::goal::{Goal, Want, What};

/// How many times its interest a bond should bring, and the company earn that owes it.
const WORTH_BORROWING: f64 = 2.0;
/// So many bonds it issues at the most for one hop of the goal's line.
const BONDS_A_HOP: usize = 3;
/// The most purchases of shares in a month.
pub(super) const LOTS_A_MONTH: usize = 20;

impl Player {
    /// What the company has to pay in a year beside its upkeep.
    pub(super) fn dues(&self) -> f64 {
        let Some(books) = self.session.books() else {
            return 0.0;
        };
        f64::from(books.yearly_overhead + books.chairman_salary)
            + books.debt() * books.mean_bond_rate()
            + f64::from(books.shares) * f64::from(books.dividend_rate)
    }

    pub(super) fn deal(&mut self, deal: Deal) -> bool {
        self.order(SessionOrder::Deal(deal)).is_ok()
    }

    /// The last full year's profit, by which a game with towers and sheds goes in laying the
    /// goal's line. Nothing in its first year, and in every other game.
    pub(super) fn earned_of_late(&self) -> f64 {
        let asks = self.session.has_services() && self.session.month() >= 12;
        let books = self.session.books().filter(|_| asks);
        let profit = books.and_then(|books| books.profit(1));
        profit.unwrap_or(f64::NEG_INFINITY)
    }

    /// What is put by for the next hop of the goal's line: its price, by a company that made
    /// as much in the last year.
    pub(super) fn saves_for_a_hop(&self, price: f64) -> f64 {
        if self.earned_of_late() >= price {
            price
        } else {
            0.0
        }
    }

    /// Whether the next hop of the goal's line can be paid, with [`BONDS_A_HOP`] bonds at the
    /// most, which are issued then. A company that nobody lends to does not lay so: a hop
    /// would take what it has to live on.
    pub(super) fn funds_for_a_hop(&mut self, price: f64) -> bool {
        let Ok(bond) = self.session.quote(Deal::IssueBond) else {
            return false;
        };
        let brings = (bond.sum - bond.fee) as f64;
        let count = ((price - self.spare()) / brings).ceil().max(0.0) as usize;
        self.cash() >= 0.0 && count <= BONDS_A_HOP && (0..count).all(|_| self.deal(Deal::IssueBond))
    }

    /// Borrows for a line it cannot pay for, where that is worth it.
    pub(super) fn borrow(&mut self, left: f64, objective: &str) {
        if left < 5.0 || self.cash() < 0.0 {
            return;
        }
        let Ok(bond) = self.session.quote(Deal::IssueBond) else {
            return;
        };
        if let Some(books) = self.session.books().filter(|_| self.session.month() >= 12) {
            let paid = -books.line(Line::Interest, 1).unwrap_or(0.0).min(0.0);
            let earned = books.profit(1).unwrap_or(0.0) + paid;
            let due = books.debt() * books.mean_bond_rate() + f64::from(BOND) * bond.rate;
            if earned < WORTH_BORROWING * due {
                return;
            }
        }
        let have = self.spare();
        let with = have + (bond.sum - bond.fee) as f64;
        let (best, alternative) = best_investment(
            self.plans(with, None, None).into_iter(),
            self.trace && self.visible_objectives,
        );
        let Some(plan) = best else {
            return;
        };
        let gain = plan.return_per_dollar();
        let cost = plan.cost;
        let first = self.session.orders().len() + 1;
        if cost > have && gain > WORTH_BORROWING * bond.rate && self.deal(Deal::IssueBond) {
            if self.trace {
                let mut decision = serde_json::json!({
                    "date": self.session.date().map(|date| date.to_string()),
                    "tick": self.session.tick(),
                    "after_seq": self.session.orders().len(),
                    "reason": "The best candidate costs more than available cash and its projected return exceeds twice the bond rate",
                    "estimated_cost": cost,
                    "budget": have,
                    "return_rate": gain,
                    "bond_rate": bond.rate,
                });
                if self.visible_objectives {
                    decision["first_seq"] = serde_json::json!(first);
                    decision["objective"] = serde_json::json!(objective);
                    decision["forecast_selected"] = self.route_forecast(&plan);
                    decision["forecast_alternative"] = serde_json::json!(alternative
                        .as_ref()
                        .map(|plan| self.route_forecast(plan)));
                    decision["borrow_quote"] = serde_json::json!({
                        "principal": bond.sum,
                        "fee": bond.fee,
                        "rate": bond.rate,
                        "funds_with_bond": with,
                        "minimum_return_rate": WORTH_BORROWING * bond.rate,
                    });
                }
                self.decisions.push(decision);
            }
            let (sum, rate) = (BOND / 1_000, bond.rate * 100.0);
            self.note(format!("borrowed ${sum}K at {rate:.0} %"));
        }
    }

    /// The rest of the rule, once a month, after what was built. `keep` dollars are kept
    /// for the goal, and `idle` says that nothing was found to build.
    pub(super) fn look_after_the_money(&mut self, goal: &Goal, left: f64, keep: f64, idle: bool) {
        let Some(books) = self.session.books() else {
            return;
        };
        let loss = books.profit(1).is_some_and(|profit| profit < 0.0);
        if self.session.has_pull() && self.cash() < 0.0 && loss && self.deal(Deal::Bankruptcy) {
            self.note("declared bankruptcy".to_string());
            return;
        }
        let asks = |want: &Want| matches!(want.what, What::NetWorth(_));
        let worth = goal.wants.iter().any(asks);
        let short = |want: &Want| matches!(want.what, What::Cash(_)) && !want.done;
        let saving = left < 5.0 && goal.wants.iter().any(short);
        let month = self.session.month();
        let spare = self.spare() - keep;
        if idle && !books.bonds.is_empty() && spare > 3.0 * f64::from(BOND) {
            let bonds = books.bonds.iter().enumerate();
            let dearest = bonds.max_by(|a, b| a.1.rate.total_cmp(&b.1.rate));
            if let Some((index, bond)) = dearest {
                if self.deal(Deal::RepayBond(index)) {
                    self.note(format!("repaid ${}K", bond.principal / 1_000));
                }
            }
        }
        if worth && month.is_multiple_of(12) {
            let profit = books.profit(1).unwrap_or(0.0).max(0.0);
            let half = (profit / 2.0 / f64::from(books.shares) * 100.0) as u32;
            let most = self.session.most_dividend().unwrap_or(0);
            let new = if saving || keep > 0.0 {
                0
            } else {
                half.min(most)
            };
            let now = (f64::from(books.dividend_rate) * 100.0).round() as u32;
            // The founder's stands until there is a year to go by.
            if month > 0 && new != now && self.deal(Deal::SetDividend(new)) {
                self.note(format!("set the dividend to {new} cents"));
            }
        }
        if worth && idle && !saving && month.is_multiple_of(3) && left > 0.5 {
            let price = self.session.quote(Deal::BuyBackShares);
            let price = price.map_or(f64::INFINITY, |quote| (quote.sum + quote.fee) as f64);
            if price < 0.5 * spare && self.deal(Deal::BuyBackShares) {
                self.note("the company bought shares back".to_string());
            }
        }
        for _ in 0..LOTS_A_MONTH {
            let lot = self.session.lot_to_buy();
            let quote = self.session.quote(Deal::BuyShares(lot));
            let paid = quote.is_ok_and(|quote| !quote.margin && quote.left >= 0);
            if !paid || !self.deal(Deal::BuyShares(lot)) {
                break;
            }
        }
    }
}
