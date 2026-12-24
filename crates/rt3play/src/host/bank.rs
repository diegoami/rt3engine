//! What the window says of the company's money and the player's (#403): the pages of the
//! company and of the stock market, and the question before each deal, in words for
//! somebody who has never owned a share.

use engine::money::{Deal, Quote};
use engine::session::SessionOrder;
use rt3_kit::companies::{Finance, Line, BOND_YEARS, LEAST_RATING, MOST_BONDS};

use super::{money, words, ActionError, SessionHost};
use crate::railway::{BankPage, BankView, DealCard, Step};

/// Dollars and cents, as a dividend is given.
pub(crate) fn cents(sum: u32) -> String {
    format!("${}.{:02}", sum / 100, sum % 100)
}

/// A number with its thousands apart.
fn count(number: i64) -> String {
    let sum = money(number as f64 * 1_000.0);
    sum.trim_start_matches('$')
        .trim_end_matches('K')
        .to_string()
}

fn percent(rate: f64) -> String {
    format!("{:.0}%", rate * 100.0)
}

fn row(what: &str, sum: String) -> [String; 2] {
    [what.to_string(), sum]
}

fn deal(deal: Deal, words: String) -> (Step, String) {
    (Step::Deal(deal), words)
}

fn page(page: BankPage, words: &str) -> (Step, String) {
    (Step::Page(page), words.to_string())
}

impl SessionHost {
    /// Tells the host which page is open in the window and which deal is asked about:
    /// they are read only then.
    pub fn read_bank(&mut self, page: Option<BankPage>, deal: Option<Deal>) {
        self.bank = (page, deal);
    }

    /// Makes a deal, which was asked about.
    pub fn make_deal(&mut self, deal: Deal) -> Result<(), ActionError> {
        self.flush()?;
        self.apply(SessionOrder::Deal(deal))?;
        self.core.forget_refusal();
        self.read_industries();
        Ok(())
    }

    /// The open page.
    pub(super) fn bank_view(&self) -> Option<BankView> {
        let books = self.session.books()?;
        Some(match self.bank.0? {
            BankPage::Company => self.company_page(&books)?,
            BankPage::Bonds => self.bonds_page(&books)?,
            BankPage::Shares => self.shares_page(&books)?,
            BankPage::Dividend => self.dividend_page(&books)?,
            BankPage::Exchange => self.exchange_page(&books)?,
            BankPage::Other(company) => self.rivals_page(company)?,
        })
    }

    fn company_page(&self, books: &Finance) -> Option<BankView> {
        let session = &self.session;
        let bars = session.bars()?;
        let year = session.date()?.year;
        let assets = session.assets();
        let earned = books.profit(0)?;
        let made = if earned < 0.0 { "Lost" } else { "Earned" };
        let mut rows = vec![
            row("Cash", money(assets.cash)),
            row("Track, trains and the rest", {
                money(assets.book_value() - assets.cash + assets.bonds)
            }),
            row("Owed on bonds", money(assets.bonds)),
            row("Worth, less what it owes", money(assets.book_value())),
            row(&format!("{made} in {year} so far"), money(earned.abs())),
        ];
        if let Some(last) = books
            .profit(1)
            .filter(|_| year > u32::from(books.founded_year))
        {
            let made = if last < 0.0 { "Lost" } else { "Earned" };
            rows.push(row(&format!("{made} in {}", year - 1), money(last.abs())));
        }
        let office = f64::from(books.yearly_overhead + books.chairman_salary);
        rows.push(row("Office and your salary, a year", money(office)));
        rows.push(row(
            "Credit, from 0 to 10",
            session.credit_rating()?.to_string(),
        ));
        rows.push(row(
            "Price of a share",
            format!("${}", session.share_price()?),
        ));
        let mut steps = vec![
            page(BankPage::Bonds, "Bonds"),
            page(BankPage::Shares, "Shares"),
            page(BankPage::Dividend, "Dividend"),
        ];
        if !bars.bankruptcy && session.quote(Deal::Bankruptcy).is_ok() {
            steps.push(deal(Deal::Bankruptcy, "Go bankrupt".to_string()));
        }
        Some(BankView {
            title: "Your company".to_string(),
            rows,
            steps,
            ..BankView::default()
        })
    }

    fn bonds_page(&self, books: &Finance) -> Option<BankView> {
        let bars = self.session.bars()?;
        let interest = books.debt() * books.mean_bond_rate();
        let rating = self.session.credit_rating()?;
        let mut rows = vec![
            row("Owed on bonds", money(books.debt())),
            row("Interest, a year", money(interest)),
            row("Credit, from 0 to 10", rating.to_string()),
        ];
        rows.truncate(if books.bonds.is_empty() {
            3
        } else {
            rows.len()
        });
        let words = if bars.bonds {
            "This scenario lets no company borrow.".to_string()
        } else {
            format!(
                "A bond is a loan. Lenders want credit of {LEAST_RATING} or better: earn well, \
                 owe little, and grow."
            )
        };
        let mut steps = Vec::new();
        if !bars.bonds {
            steps.push(deal(Deal::IssueBond, "Borrow".to_string()));
            steps.extend(books.bonds.iter().enumerate().map(|(index, bond)| {
                let sum = money(f64::from(bond.principal));
                let rate = percent(f64::from(bond.rate));
                deal(Deal::RepayBond(index), format!("Repay {sum} at {rate}"))
            }));
        }
        steps.push(page(BankPage::Company, "Back"));
        Some(BankView {
            title: format!("Bonds: {} of {MOST_BONDS}", books.bonds.len()),
            rows,
            words: vec![words],
            steps,
        })
    }

    fn shares_page(&self, books: &Finance) -> Option<BankView> {
        let session = &self.session;
        let (purse, bars) = (session.purse()?, session.bars()?);
        let shares = i64::from(books.shares);
        let rows = vec![
            row("Price of a share", format!("${}", session.share_price()?)),
            row("Shares there are", count(shares)),
            row("Yours", count(purse.shares)),
            row("Other people's", count(shares - purse.shares)),
        ];
        let words = if bars.stock {
            "This scenario lets no company sell or buy back shares."
        } else {
            "Each share is a part of your company. New ones bring cash without interest, and each \
             part is then smaller."
        };
        let mut steps = Vec::new();
        if !bars.stock {
            steps.push(deal(Deal::IssueShares, "Sell new shares".to_string()));
            steps.push(deal(Deal::BuyBackShares, "Buy shares back".to_string()));
        }
        steps.push(page(BankPage::Company, "Back"));
        Some(BankView {
            title: "Shares of your company".to_string(),
            rows,
            words: vec![words.to_string()],
            steps,
        })
    }

    fn dividend_page(&self, books: &Finance) -> Option<BankView> {
        let session = &self.session;
        let bars = session.bars()?;
        let now = (f64::from(books.dividend_rate) * 100.0).round() as u32;
        let most = session.most_dividend()?.max(now);
        let shares = i64::from(books.shares);
        let all = |cents: u32| money(shares as f64 * f64::from(cents) / 100.0);
        let rows = vec![
            row("Paid a share, a year", cents(now)),
            row("In all, a year", all(now)),
            row("The most the board allows", cents(most)),
        ];
        let words = if bars.dividend {
            "This scenario keeps the dividend as it is."
        } else {
            "The company pays it to everybody who has shares, you too, in March, June, September \
             and December. People pay more for shares that pay well."
        };
        // The original goes by more where there is more (`0x004c5140`).
        let by = (((f64::from(now) / 6.0 + 2.5) / 5.0) as u32 * 5).max(5);
        let mut steps = Vec::new();
        if !bars.dividend {
            let less = now.saturating_sub(by);
            let more = (now + by).min(most);
            if now > 0 {
                steps.push(deal(
                    Deal::SetDividend(less),
                    format!("Pay {}", cents(less)),
                ));
            }
            if more > now {
                steps.push(deal(
                    Deal::SetDividend(more),
                    format!("Pay {}", cents(more)),
                ));
            }
        }
        steps.push(page(BankPage::Company, "Back"));
        Some(BankView {
            title: "The dividend".to_string(),
            rows,
            words: vec![words.to_string()],
            steps,
        })
    }

    fn exchange_page(&self, books: &Finance) -> Option<BankView> {
        let session = &self.session;
        let (purse, bars) = (session.purse()?, session.bars()?);
        let price = session.share_price()?;
        let mut rows = vec![
            row("Your own cash", money(purse.cash as f64)),
            row(
                &format!("Your {} shares at ${price}", count(purse.shares)),
                money(purse.stock(price) as f64),
            ),
            row("You are worth", money(purse.net_worth(price) as f64)),
        ];
        if let Some([cash, stock]) = purse.years.first() {
            rows.push(row("As last year ended", money((cash + stock) as f64)));
        }
        let year = f64::from(books.dividend_rate) * purse.shares as f64;
        rows.push(row("Dividends to you, a year", money(year)));
        rows.push(row(
            "Your salary, a year",
            money(f64::from(books.chairman_salary)),
        ));
        rows.push(row(
            "You can spend on shares",
            money(purse.power(price).max(0) as f64),
        ));
        let mut words = Vec::new();
        if purse.called.is_some() {
            words.push(format!(
                "Your broker wants {} back by the end of next month. Sell shares, or the broker \
                 does it for you.",
                money(-purse.power(price) as f64)
            ));
        } else if bars.trading {
            words.push("This scenario lets nobody buy or sell shares.".to_string());
        } else {
            words.push(
                "This is your own money, apart from the company's. Buying makes the price rise, \
                 and selling makes it fall."
                    .to_string(),
            );
        }
        let mut steps = Vec::new();
        if !bars.trading {
            let lot = session.lot_to_buy();
            steps.push(deal(Deal::BuyShares(lot), format!("Buy {}", count(lot))));
            if purse.shares > 0 {
                let lot = purse.lot().min(purse.shares);
                steps.push(deal(Deal::SellShares(lot), format!("Sell {}", count(lot))));
            }
        }
        Some(BankView {
            title: "The stock market".to_string(),
            rows,
            words,
            steps,
        })
    }

    /// The question about the deal that is asked about: what it costs, what is left and
    /// what it means later; or why it cannot be.
    pub(super) fn deal_card(&self) -> Option<DealCard> {
        let deal = self.bank.1?;
        let quote = match self.session.quote(deal) {
            Ok(quote) => quote,
            Err(refusal) => {
                let (reason, remedy) = words::deal(&refusal);
                return Some(DealCard {
                    title: format!("{reason}."),
                    lines: vec![remedy],
                    word: None,
                });
            }
        };
        let (title, lines, word) = self.asked(&quote)?;
        Some(DealCard {
            title,
            lines,
            word: Some(word.to_string()),
        })
    }

    /// What a loan, or paying one back, does to the credit, and what follows from it.
    fn credit_words(&self, deal: Deal) -> String {
        let session = &self.session;
        let (Some(now), Some(then)) = (session.credit_rating(), session.credit_after(deal)) else {
            return String::new();
        };
        let moves = if now == then {
            format!("Your credit stays at {now} of 10")
        } else {
            format!("Your credit goes from {now} to {then} of 10")
        };
        if then < LEAST_RATING {
            format!("{moves}. Nobody lends below {LEAST_RATING}, so there is no further loan until it rises.")
        } else {
            format!("{moves}. From {LEAST_RATING} on you can borrow again.")
        }
    }

    fn asked(&self, quote: &Quote) -> Option<(String, Vec<String>, &'static str)> {
        let books = self.session.books()?;
        let purse = self.session.purse()?;
        let sum = money(quote.sum as f64);
        let fee = money(quote.fee as f64);
        let left = money(quote.left as f64);
        let shares = count(quote.shares);
        let price = quote.price;
        let after = format!("The company then has {left} in cash.");
        let part = |mine: i64, all: i64| format!("{:.1}%", mine as f64 / all.max(1) as f64 * 100.0);
        let all = i64::from(books.shares);
        let credit = self.credit_words(quote.deal);
        Some(match quote.deal {
            Deal::IssueBond => {
                let year = self.session.date()?.year as i32 + BOND_YEARS;
                let interest = money(quote.sum as f64 * quote.rate);
                (
                    format!("Borrow {sum} at {}?", percent(quote.rate)),
                    vec![
                        format!("The bank keeps {fee} of it. {after}"),
                        format!(
                            "It costs {interest} a year in interest, paid four times a year, and \
                             the whole {sum} is due in {year}."
                        ),
                        credit,
                    ],
                    "Borrow",
                )
            }
            Deal::RepayBond(_) => {
                let saved = money(quote.sum as f64 * quote.rate);
                (
                    format!("Repay {sum} now?"),
                    vec![
                        format!("Paying early costs {fee} more. {after}"),
                        format!("You save {saved} of interest a year."),
                        credit,
                    ],
                    "Repay",
                )
            }
            Deal::IssueShares => (
                format!("Sell {shares} new shares at ${price}?"),
                vec![
                    format!("They bring {sum}, and the bank keeps {fee}. {after}"),
                    format!(
                        "There is no interest to pay, but the price falls, and your part of the \
                         company goes from {} to {}.",
                        part(purse.shares, all),
                        part(purse.shares, all + quote.shares)
                    ),
                ],
                "Sell",
            ),
            Deal::BuyBackShares => (
                format!("Buy back {shares} shares at ${price}?"),
                vec![
                    format!("They cost the company {sum} and {fee} for the broker. {after}"),
                    format!(
                        "The price rises, and your part of the company goes from {} to {}.",
                        part(purse.shares, all),
                        part(purse.shares, all - quote.shares)
                    ),
                ],
                "Buy",
            ),
            Deal::SetDividend(rate) => {
                let yours = money(purse.shares as f64 * f64::from(rate) / 100.0);
                (
                    format!("Pay {} a share, a year?", cents(rate)),
                    vec![
                        format!(
                            "It costs the company {sum} a year, a quarter of it each three \
                             months. {yours} of that is yours."
                        ),
                        "If the company grows weak, the board lowers it or stops it.".to_string(),
                    ],
                    "Set it",
                )
            }
            Deal::Bankruptcy => (
                "Go bankrupt?".to_string(),
                vec![
                    format!(
                        "Half of the debt, {sum}, is wiped out. All the company's cash is lost, and \
                         its lenders get new shares, half as many as there are."
                    ),
                    "Nobody lends to it again for many years.".to_string(),
                ],
                "Do it",
            ),
            Deal::BuyShares(_) => {
                let mut lines = vec![format!(
                    "They cost {sum} and {fee} for the broker, of your own money. You then have \
                     {left}."
                )];
                if quote.margin {
                    lines.push(
                        "You borrow for it from the broker, with your shares as the pledge. It \
                         costs interest each month. If the price falls far, you must sell to pay \
                         it back."
                            .to_string(),
                    );
                } else {
                    lines.push(format!(
                        "You then own {} of the company, and gain or lose as its price moves.",
                        part(purse.shares + quote.shares, all)
                    ));
                }
                (format!("Buy {shares} shares at ${price}?"), lines, "Buy")
            }
            Deal::SellShares(_) => (
                format!("Sell {shares} shares at ${price}?"),
                vec![
                    format!(
                        "They bring you {sum}, less {fee} for the broker. You then have {left}."
                    ),
                    format!(
                        "You still own {} of the company. Selling lowers the price of what you \
                         keep.",
                        part(purse.shares - quote.shares, all)
                    ),
                ],
                "Sell",
            ),
        })
    }

    /// The lines of the books by the year, for the ledger: what came in, what it cost and
    /// what was left.
    pub(super) fn book_rows(&self, years_ago: usize) -> Vec<(String, f64)> {
        let Some(books) = self.session.books() else {
            return Vec::new();
        };
        let lines = [
            (Line::IndustryProfits, "Industry"),
            (Line::TrackMaintenance, "Keeping track"),
            (Line::StationMaintenance, "Keeping stations"),
            (Line::TrainMaintenance, "Keeping trains"),
            (Line::Fuel, "Running trains"),
            (Line::Interest, "Interest"),
            (Line::Overhead, "Office"),
            (Line::Salaries, "Salaries"),
            (Line::MiscCosts, "Fees"),
        ];
        let line = |(line, name): (Line, &str)| {
            let sum = books.line(line, years_ago)?;
            // Cash earns interest each month and a loan costs it each quarter, in one
            // line: early in a year it is money that came in.
            let name = match (line, sum > 0.0) {
                (Line::Interest, true) => "Interest on your cash",
                (Line::Interest, false) => "Interest on what you owe",
                _ => name,
            };
            (sum.abs() >= 0.5).then(|| (name.to_string(), sum))
        };
        let mut rows: Vec<(String, f64)> = lines.into_iter().filter_map(line).collect();
        if let Some(profit) = books.profit(years_ago) {
            rows.push(("Left over".to_string(), profit));
        }
        rows
    }
}

/// What was done, for the words over the world.
pub(crate) fn done(deal: Deal) -> &'static str {
    match deal {
        Deal::IssueBond => "The money is there",
        Deal::RepayBond(_) => "The bond is repaid",
        Deal::IssueShares => "The shares are sold",
        Deal::BuyBackShares => "The shares are bought back",
        Deal::SetDividend(_) => "The dividend is set",
        Deal::Bankruptcy => "The company went bankrupt",
        Deal::BuyShares(_) => "The shares are yours",
        Deal::SellShares(_) => "The shares are sold",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_written_as_people_write_them() {
        assert_eq!(count(20_000), "20,000");
        assert_eq!(count(1_000), "1,000");
        assert_eq!(cents(125), "$1.25");
        assert_eq!(cents(5), "$0.05");
        assert_eq!(percent(0.11), "11%");
    }
}
