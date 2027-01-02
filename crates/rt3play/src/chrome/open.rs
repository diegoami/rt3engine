//! What stands open over the world, in words that do not change: the record of a run
//! says so beside its pictures, and a script that plays by the clock waits for it (#412).

use super::*;
use crate::news::Kind;

impl Chrome {
    /// The open sheets and menus, those that take the pointer first in front. Nothing of
    /// the map's own words is in it.
    pub fn open(&self) -> Vec<String> {
        let mut open = Vec::new();
        let mut add = |there: bool, words: &str| {
            if there {
                open.push(words.to_string());
            }
        };
        add(self.menu_open(), "menu");
        add(self.file, "file menu");
        add(self.name_rect().is_some(), "name");
        add(self.founding_rect().is_some(), "founding");
        add(self.briefing, "briefing");
        add(self.plan_opens(), "plan of the month");
        add(self.deciding_page().is_some(), "who decides");
        // A script that plays waits for the bot too.
        add(self.bot_is_busy(), "the bot at work");
        let news = match self.news_sheet() {
            None => String::new(),
            Some(Sheet::Status) => "how it stands".to_string(),
            Some(Sheet::Lasting) => "how long things last".to_string(),
            Some(Sheet::List) => "all news".to_string(),
            Some(Sheet::Card(index)) => {
                let kind = self.card().map_or(Kind::Dialog, |card| card.kind);
                let kind = match kind {
                    Kind::Newspaper => "newspaper",
                    Kind::Choice => "question",
                    Kind::Dialog | Kind::Message => "message",
                };
                // What was read before can be read again.
                let again = index < self.told();
                let again = if again { " again" } else { "" };
                format!("news {}{again}: {kind}", index + 1)
            }
        };
        add(!news.is_empty(), &news);
        let ledger = self.wants_ledger().is_some();
        add(ledger, "ledger");
        add(!ledger && self.cargo_desk_rect().is_some(), "cargo choice");
        if let (Some(page), deal) = self.wants_bank() {
            let words = match page {
                BankPage::Company => "company money",
                BankPage::Bonds => "bonds",
                BankPage::Shares => "shares",
                BankPage::Dividend => "dividend",
                BankPage::Exchange => "stock market",
                BankPage::Other(_) => "another company",
                BankPage::Stock(_) => "shares of another company",
                BankPage::Country(_) => "standing with a country",
                BankPage::Offer(..) => "offer to merge",
            };
            add(true, words);
            add(deal.is_some(), "question of money");
        }
        add(self.result_open(), "result");
        add(self.novelty_rect().is_some(), "something new");
        add(self.retire_rect().is_some(), "question to retire");
        add(self.rights_rect().is_some(), "rights");
        if self.industry_rect().is_some() {
            let asks = self.dealing || self.railway.site.is_some();
            add(
                true,
                if asks {
                    "question of industry"
                } else {
                    "industry"
                },
            );
        }
        let second = self.railway.take.as_ref().is_some_and(|card| card.second);
        let asks = match second {
            true => "question of a second track",
            false => "question to take down",
        };
        add(self.take_rect().is_some(), asks);
        add(self.train_rect().is_some(), "train window");
        open
    }
}
