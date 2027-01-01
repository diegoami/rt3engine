//! The page of a player who has lost their company (#764): what they still have, and what is
//! open to them. The rule is the engine's (`docs/evidence/without-a-company-v1.md`).

use engine::money::Loss;
use rt3_kit::companies::Range;

use super::bank::shortened;
use super::countries::lost_without_a_company;
use super::{count, money, SessionHost};
use crate::railway::{BankPage, BankView, Step};

/// So many companies have a line for the votes; all have a button.
const LINES: usize = 3;

impl SessionHost {
    /// That page, for one who goes on without a company.
    pub(super) fn alone_page(&self) -> Option<BankView> {
        let session = &self.session;
        let alone = session.without_a_company()?;
        let purse = session.purse()?;
        let row = |what: &str, sum: String| [what.to_string(), sum];
        let how = match alone.loss {
            Loss::Dismissed => "Dismissed in",
            Loss::WoundUp => "Wound up in",
        };
        let held: i64 = session.stakes().iter().map(|(_, held, at)| held * at).sum();
        let old = purse.stock(session.share_price().unwrap_or(0));
        let power = session.purchasing_power().unwrap_or(purse.cash).max(0);
        let mut rows = vec![
            row(how, alone.since.to_string()),
            row("Your own cash", money(purse.cash as f64)),
            row("Your shares", money((held + old) as f64)),
            row("You can spend", money(power as f64)),
        ];
        let name = |company: u32| {
            let one = self.rival(company);
            one.map_or(String::new(), |one| shortened(one.name))
        };
        for (company, outlook, _) in alone.chairs.iter().take(LINES) {
            let votes = format!("{} of {}", count(outlook.yours), count(outlook.needed));
            rows.push(row(&format!("To ask for {}", name(*company)), votes));
        }
        let mut words = Vec::new();
        if let Some(lost) = lost_without_a_company(session) {
            words.push(format!("Without a medal the scenario is lost {lost}."));
        }
        words.push(if alone.may_found {
            let own = session.own_money_to_found_with().map_or(0, |own| own.most);
            let theirs = Range::outside_for(own, session.reputation()).most;
            format!(
                "You can found another company, with up to {} of your own and {} of investors.",
                money(own as f64),
                money(theirs as f64)
            )
        } else if alone.founding_barred {
            "This map lets nobody found a second company.".to_string()
        } else {
            "With $80,000 to spend you could found another company.".to_string()
        });
        if !alone.chairs.is_empty() {
            words.push(
                "With a tenth of the shares you can ask for a company's chair: Run it, on its page."
                    .to_string(),
            );
        }
        let mut steps = Vec::new();
        if alone.may_found {
            steps.push((Step::Found, "Found another".to_string()));
        }
        if alone.may_trade {
            steps.push((Step::Page(BankPage::Exchange), "Stock market".to_string()));
        }
        let chairs = alone.chairs.iter().map(|(company, ..)| *company);
        steps.extend(chairs.map(|one| (Step::Page(BankPage::Other(one)), name(one))));
        Some(BankView {
            title: "You run no company".to_string(),
            rows,
            words,
            steps,
            face: Some(self.own_face()),
        })
    }
}
