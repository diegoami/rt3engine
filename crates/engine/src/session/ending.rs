//! How the player loses their company (#433, `docs/evidence/mergers-v1.md`): each year its
//! shareholders judge the player, and its creditors look at what it has left. Both warn a
//! year before (`0x00428ad0`).
//!
//! Declared: the original lets a player go on without a company and found another. Here one
//! who loses theirs has lost the scenario, if it was not decided before. The clock can run on,
//! and the player keeps their own cash and shares.

use rt3_kit::companies::Confidence;
use rt3_kit::companies::Finance;

use super::fleet::Fleet;
use super::{Outcome, ScenarioDate, Session, SessionOrder};
use crate::money::{Deal, Loss, MoneyNews};

impl Session {
    /// How the player lost their company, if they did.
    pub fn company_lost(&self) -> Option<Loss> {
        self.lost.map(|(_, loss)| loss)
    }

    /// When that was.
    pub fn company_lost_on(&self) -> Option<ScenarioDate> {
        self.lost.map(|(date, _)| date)
    }

    /// Whether an order can be given by somebody without a company.
    pub(super) fn is_open_to_anybody(&self, order: &SessionOrder) -> bool {
        matches!(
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
        self.tell_money(MoneyNews::CompanyLost(loss));
        if self.outcome == Outcome::Pending {
            self.outcome = Outcome::Lost { date };
        }
    }
}
