//! How the player loses their company (#433, `docs/evidence/mergers-v1.md`): each year its
//! shareholders judge the player, and its creditors look at what it has left. Both warn a
//! year before (`0x00428ad0`).
//!
//! Since `money` 6 the player then goes on without one, with their own cash and shares, as in
//! the original (`docs/evidence/without-a-company-v1.md`): the scenario is judged as before, and
//! they may found another or take the chair of one. Before, they had lost the scenario, if it
//! was not decided.

use rt3_kit::companies::Confidence;
use rt3_kit::companies::Finance;

use super::fleet::Fleet;
use super::{Outcome, ScenarioDate, Session, SessionOrder};
use crate::money::{Deal, Loss, MoneyNews, GOES_ON_VERSION};

impl Session {
    /// How the player lost their company, if they did.
    pub fn company_lost(&self) -> Option<Loss> {
        self.lost.map(|(_, loss)| loss)
    }

    /// When that was.
    pub fn company_lost_on(&self) -> Option<ScenarioDate> {
        self.lost.map(|(date, _)| date)
    }

    /// Whether somebody who loses their company goes on in this game.
    pub fn goes_on_without_a_company(&self) -> bool {
        let money = self.money.as_deref();
        money.is_some_and(|money| money.version() >= GOES_ON_VERSION)
    }

    /// Whether an order can be given by somebody without a company.
    pub(super) fn is_open_to_anybody(&self, order: &SessionOrder) -> bool {
        let anew = matches!(
            order,
            SessionOrder::FoundCompany { .. } | SessionOrder::Deal(Deal::TakeOver { .. })
        );
        (anew && self.goes_on_without_a_company())
            || matches!(
                order,
                SessionOrder::SetHorizon { .. }
                    | SessionOrder::AnswerChoice { .. }
                    | SessionOrder::Deal(
                        Deal::BuySharesOf { .. } | Deal::SellSharesOf { .. } | Deal::SellShares(_)
                    )
            )
    }

    /// The year that ends is judged by the company's shareholders and its creditors.
    pub(super) fn judge_the_player(&mut self, date: ScenarioDate) {
        let Some(money) = self.money.as_deref().filter(|money| money.version() >= 2) else {
            return;
        };
        let barred = self.bars().is_none_or(|bars| bars.dismissal);
        let Some(books) = self.books().filter(|_| !barred && self.lost.is_none()) else {
            return;
        };
        let (year, warned) = (date.year as u16, money.warned());
        let held = self.held_by_others();
        let public = i64::from(books.shares) - money.purse().shares - held;
        // Declared: of a company that was on the map the years before the game are not the
        // player's. Those of a save are.
        let start = self.start.filter(|_| !money.of_the_player());
        let since = start.map_or(0, |start| start.year as i32);
        // Nor are those of a chairman the player followed.
        let since = match self.runs_another() {
            true => since.max(i32::from(books.chaired_since)),
            false => since,
        };
        if books.confidence(year, since, public, held) == Confidence::Lost {
            if warned + 1 < date.year {
                if let Some(money) = &mut self.money {
                    money.warn(date.year);
                }
                self.tell_money(MoneyNews::ShareholdersWarn);
            } else {
                self.lose_the_company(date, Loss::Dismissed);
                return;
            }
        }
        let [warns, ends] = Finance::years_before_creditors();
        match books.failing_years(false, year) {
            years if years >= ends => self.lose_the_company(date, Loss::WoundUp),
            years if years >= warns => self.tell_money(MoneyNews::CreditorsWarn),
            _ => {}
        }
    }

    fn lose_the_company(&mut self, date: ScenarioDate, loss: Loss) {
        self.lost = Some((date, loss));
        if loss == Loss::WoundUp {
            // Its trains are sold, its shares are worth nothing, and its track stands.
            self.fleet = self.fleet.take().map(|own| Fleet::of(own.version()));
            if let Some(money) = &mut self.money {
                money.books_mut().active = false;
                money.purse_mut().shares = 0;
            }
            let own = self.own_party().id as u32;
            if let Some(rivals) = &mut self.rivals {
                rivals.stakes.forget(own);
            }
        }
        if self.goes_on_without_a_company() {
            let year = date.year as i32;
            if let Some(money) = &mut self.money {
                // What the shareholders think of them goes with them.
                let standing = money.books().standing_of_who_leaves(year);
                money.reputation = standing;
                money.books_mut().new_chairman(0, 0, year);
            }
        }
        self.tell_money(MoneyNews::CompanyLost(loss));
        if self.goes_on_without_a_company() {
            return;
        }
        if self.outcome == Outcome::Pending {
            self.outcome = Outcome::Lost { date };
        }
    }
}
