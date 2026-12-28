//! What the window says of the company's money and the player's (#403): the pages of the
//! company and of the stock market, and the question before each deal, in words for
//! somebody who has never owned a share.

use engine::money::{Deal, MoneyRefusal, Quote};
use engine::session::SessionOrder;
use rt3_kit::companies::{Finance, Line, BOND_YEARS, LEAST_RATING, MOST_BONDS};

use super::{money, words, ActionError, SessionHost};
use crate::railway::{BankPage, BankView, DealCard, Step};

/// Dollars and cents, as a dividend is given.
pub(crate) fn cents(sum: u32) -> String {
    format!("${}.{:02}", sum / 100, sum % 100)
}

/// A number with its thousands apart.
pub(crate) fn count(number: i64) -> String {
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
            BankPage::Others => self.others_page()?,
            BankPage::Stock(company) => self.stock_page(company)?,
            BankPage::Offer(company, price) => self.offer_page(company, i64::from(price))?,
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
        let mut rows = vec![
            row("Price of a share", format!("${}", session.share_price()?)),
            row("Shares there are", count(shares)),
            row("Yours", count(purse.shares)),
        ];
        let own = self.own_company();
        let others: i64 = (session.holders_of(own).0.iter())
            .filter(|(name, _)| name != "You")
            .map(|(_, held)| held)
            .sum();
        if others > 0 {
            rows.push(row("Other chairmen's", count(others)));
        }
        rows.push(row(
            if others > 0 {
                "The public's"
            } else {
                "Other people's"
            },
            count(shares - purse.shares - others),
        ));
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
        ];
        let others: i64 = (session.stakes().iter())
            .map(|(_, shares, price)| shares * price)
            .sum();
        if others > 0 {
            rows.push(row("Your shares of others", money(others as f64)));
        }
        rows.push(row(
            "You are worth",
            money((purse.net_worth(price) + others) as f64),
        ));
        // With a call of the broker's, and with shares of others, there is more to say here.
        let short = purse.called.is_some();
        if let Some([cash, stock]) = purse.years.first().filter(|_| others == 0 && !short) {
            rows.push(row("As last year ended", money((cash + stock) as f64)));
        }
        let year = f64::from(books.dividend_rate) * purse.shares as f64;
        if !short {
            rows.push(row("Dividends to you, a year", money(year)));
            rows.push(row(
                "Your salary, a year",
                money(f64::from(books.chairman_salary)),
            ));
        }
        rows.push(row(
            "You can spend on shares",
            money(session.purchasing_power()?.max(0) as f64),
        ));
        let mut words = Vec::new();
        if purse.called.is_some() {
            words.push(format!(
                "Your broker wants {} back by the end of next month. Sell shares, or the broker \
                 does it for you.",
                money(-session.purchasing_power()? as f64)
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
            let goes_on = |one: &engine::session::RivalView| one.ended.is_none();
            if session.deals_in_others() && session.rivals().iter().any(goes_on) {
                steps.push(page(BankPage::Others, "Others"));
            }
        }
        Some(BankView {
            title: "The stock market".to_string(),
            rows,
            words,
            steps,
        })
    }

    /// The number of the player's company.
    fn own_company(&self) -> u32 {
        self.session.own_number()
    }

    /// Every other company whose shares can be had, each with its price on a button.
    fn others_page(&self) -> Option<BankView> {
        let session = &self.session;
        let all = session.rivals();
        let all: Vec<_> = all.iter().filter(|one| one.ended.is_none()).collect();
        let held: i64 = (session.stakes().iter())
            .map(|(_, shares, price)| shares * price)
            .sum();
        let mut steps: Vec<(Step, String)> = (all.iter())
            .map(|one| {
                let label = format!("{} ${}", shortened(one.name), one.share_price);
                page(BankPage::Stock(one.id), &label)
            })
            .collect();
        steps.push(page(BankPage::Exchange, "Back"));
        Some(BankView {
            title: "Shares of other companies".to_string(),
            rows: vec![
                row("Companies", all.len().to_string()),
                row("Your shares of them", money(held as f64)),
            ],
            words: vec!["Choose one to see who has its shares, and to buy or sell.".to_string()],
            steps,
        })
    }

    /// The shares of another company: who has them, and what the player can do.
    fn stock_page(&self, company: u32) -> Option<BankView> {
        let session = &self.session;
        let one = self.rival(company)?;
        if one.ended.is_some() {
            return self.rivals_page(company);
        }
        let (purse, bars) = (session.purse()?, session.bars()?);
        let shares = i64::from(one.books.shares);
        let held = session.shares_of(company);
        let (holders, public) = session.holders_of(company);
        let mut rows = vec![
            row("Price of a share", format!("${}", one.share_price)),
            row("Shares there are", count(shares)),
            match held < 0 {
                true => row("You sold short", count(-held)),
                false => row("Yours", count(held)),
            },
        ];
        let others: Vec<&(String, i64)> =
            holders.iter().filter(|(name, _)| name != "You").collect();
        // Those who have most by name.
        for (name, held) in others.iter().take(2) {
            rows.push(row(name, count(*held)));
        }
        let more: i64 = others.iter().skip(2).map(|(_, held)| held).sum();
        if more > 0 {
            rows.push(row("Other chairmen", count(more)));
        }
        rows.push(row("The public", count(public)));
        rows.push(row("Your own cash", money(purse.cash as f64)));
        rows.push(row(
            "You can spend on shares",
            money(session.purchasing_power()?.max(0) as f64),
        ));
        let short = -held;
        let owed = "You owe these shares. If the price falls you buy them back for less. If it \
                    rises, or the company pays a dividend, you pay.";
        let words = match bars.trading {
            true => "This scenario lets nobody buy or sell shares.",
            false if short > 0 => owed,
            false => {
                "They pay you its dividend, and count for you when your company offers to buy it."
            }
        };
        let mut steps = Vec::new();
        if !bars.trading {
            let shares = session.lot_to_buy_of(company);
            let buy = Deal::BuySharesOf { company, shares };
            steps.push(deal(buy, format!("Buy {}", count(shares))));
            let shares = session.lot_to_sell_of(company);
            let sell = Deal::SellSharesOf { company, shares };
            if held > 0 {
                steps.push(deal(sell, format!("Sell {}", count(shares))));
            } else if session.can_sell_short() {
                steps.push(deal(sell, format!("Short {}", count(shares))));
            }
        }
        steps.push(page(BankPage::Other(company), "Back"));
        Some(BankView {
            title: one.name.to_string(),
            rows,
            words: vec![words.to_string()],
            steps,
        })
    }

    /// An offer for all shares of another company: what it comes to, and who may be for it.
    fn offer_page(&self, company: u32, price: i64) -> Option<BankView> {
        let session = &self.session;
        let one = self.rival(company)?;
        if one.ended.is_some() {
            return self.rivals_page(company);
        }
        let bars = session.bars()?;
        let bounds = session.outlook(company, price)?;
        // The price of its shares moves while the page is open.
        let price = price.clamp(bounds.least, bounds.most);
        let outlook = session.outlook(company, price)?;
        let cash = session.player().cash;
        let [few, many] = outlook.likely;
        let rows = vec![
            row("Price of a share now", format!("${}", outlook.least)),
            row(
                "You offer a share",
                format!(
                    "${price}, {} in all",
                    money((price * outlook.shares) as f64)
                ),
            ),
            row("Your company has in cash", money(cash)),
            row(
                "It brings in cash and debt",
                format!(
                    "{}, {}",
                    money(outlook.cash as f64),
                    money(outlook.debt as f64)
                ),
            ),
            row("Votes it takes, over", count(outlook.shares / 2)),
            row("Yours", count(outlook.yours)),
            row(
                "Of the public, likely",
                match few == many {
                    true => count(few),
                    false => format!("{} to {}", count(few), count(many)),
                },
            ),
        ];
        let words = if bars.merging {
            "This scenario lets no company buy another.".to_string()
        } else if let Some(months) = session.cools_for() {
            format!("Your last offer was voted down. You can ask again in {months} months.")
        } else {
            "A chairman mostly votes against it.".to_string()
        };
        let mut steps = Vec::new();
        if !bars.merging && session.cools_for().is_none() {
            let by = (outlook.least / 10).max(1);
            let to = |price: i64| BankPage::Offer(company, price as u32);
            let (less, more) = (
                (price - by).max(outlook.least),
                (price + by).min(outlook.most),
            );
            if less < price {
                steps.push(page(to(less), &format!("Offer ${less}")));
            }
            if more > price {
                steps.push(page(to(more), &format!("Offer ${more}")));
            }
            let offer = Deal::OfferMerger { company, price };
            steps.push(deal(offer, "Let them vote".to_string()));
        }
        steps.push(page(BankPage::Other(company), "Back"));
        Some(BankView {
            title: one.name.to_string(),
            rows,
            words: vec![words],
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
                let (reason, mut remedy) = words::deal(&refusal);
                let short = matches!(refusal, MoneyRefusal::CompanyShort(_));
                if short && matches!(deal, Deal::OfferMerger { .. }) {
                    remedy = "Offer less, borrow, sell new shares, or let your trains earn it \
                              first."
                        .to_string();
                }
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
            Deal::BuySharesOf { company, .. } => {
                let one = self.rival(company)?;
                let held = self.session.shares_of(company) + quote.shares;
                let all = i64::from(one.books.shares);
                if held - quote.shares < 0 {
                    let rest = match held < 0 {
                        true => format!("You still owe {} of them.", count(-held)),
                        false => "You then owe none any more.".to_string(),
                    };
                    let cost = format!(
                        "They cost {sum} and {fee} for the broker, of your own money. You then \
                         have {left}."
                    );
                    return Some((
                        format!("Buy back {shares} shares at ${price}?"),
                        vec![cost, rest],
                        "Buy",
                    ));
                }
                let mut lines = vec![
                    format!(
                        "They cost {sum} and {fee} for the broker, of your own money. You then \
                         have {left}."
                    ),
                    format!("You then own {} of {}.", part(held, all), one.name),
                ];
                if quote.margin {
                    lines.push(
                        "You borrow for it, with all your shares as the pledge, and pay interest \
                         each month. If prices fall far, you must sell."
                            .to_string(),
                    );
                }
                (format!("Buy {shares} shares at ${price}?"), lines, "Buy")
            }
            Deal::SellSharesOf { company, .. } => {
                let one = self.rival(company)?;
                let held = self.session.shares_of(company) - quote.shares;
                let all = i64::from(one.books.shares);
                if held < 0 {
                    let title = format!("Sell {shares} shares you do not have, at ${price}?");
                    let lines = vec![
                        format!(
                            "The broker lends them to you. They bring {sum}, less {fee}. You then \
                             have {left}, and owe {} shares.",
                            count(-held)
                        ),
                        "If the price falls, you buy them back for less. If it rises far, or the \
                         public runs short of them, you must buy them back at a loss."
                            .to_string(),
                    ];
                    return Some((title, lines, "Sell"));
                }
                (
                    format!("Sell {shares} shares at ${price}?"),
                    vec![
                        format!(
                            "They bring you {sum}, less {fee} for the broker. You then have \
                             {left}."
                        ),
                        format!("You still own {} of {}.", part(held, all), one.name),
                    ],
                    "Sell",
                )
            }
            Deal::OfferMerger { company, price } => {
                let one = self.rival(company)?;
                let outlook = self.session.outlook(company, price)?;
                (
                    format!("Offer ${price} a share for {}?", one.name),
                    vec![
                        format!(
                            "If more than half vote for it, your company pays {sum} and keeps \
                             {left}. It gets {} in cash and {} of debt with it.",
                            money(outlook.cash as f64),
                            money(outlook.debt as f64)
                        ),
                        "If they vote it down, nothing is paid, and you can ask again in a year."
                            .to_string(),
                    ],
                    "Offer",
                )
            }
            Deal::BuyRailway { company } => {
                let one = self.rival(company)?;
                (
                    format!("Buy what is left of {}?", one.name),
                    vec![
                        format!(
                            "{sum} for {} of track and {}. {after}",
                            super::standing::of(one.miles, "mile"),
                            super::standing::of(one.stations.len(), "station")
                        ),
                        "It has no trains, and costs upkeep from now on. Undo does not reach it."
                            .to_string(),
                    ],
                    "Buy",
                )
            }
            Deal::TakeOver { company } => {
                let one = self.rival(company)?;
                let outlook = self.session.chair_outlook(company)?;
                let [few, many] = outlook.likely;
                (
                    format!("Call a vote to become chairman of {}?", one.name),
                    vec![
                        format!(
                            "It takes over {} votes. You have {}, and of the public likely {} to \
                             {} are for you.",
                            count(outlook.shares / 2),
                            count(outlook.yours),
                            count(few),
                            count(many)
                        ),
                        "If you win, you give up your own company and all it has, and the goals \
                         look at the new one. You keep your cash and all your shares. If you \
                         lose, you can ask again in a year."
                            .to_string(),
                    ],
                    "Vote",
                )
            }
        })
    }

    /// The lines of the books by the year, for the ledger: what came in, what it cost and
    /// what was left. The `freight` above them is all that the trains were paid, and the books
    /// have what the company kept of it.
    pub(super) fn book_rows(&self, years_ago: usize, freight: f64) -> Vec<(String, f64)> {
        let Some(books) = self.session.books() else {
            return Vec::new();
        };
        let lines = [
            (Line::MiscRevenue, "Bonuses, use of your track"),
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
        let kept = [Line::ExpressRevenue, Line::FreightRevenue].map(|line| {
            let sum = books.line(line, years_ago);
            sum.unwrap_or(0.0)
        });
        let given = freight - kept[0] - kept[1];
        let mut rows: Vec<(String, f64)> = Vec::new();
        if self.session.shares_track() && given >= 0.5 {
            rows.push(("To others, for their track".to_string(), -given));
        }
        rows.extend(lines.into_iter().filter_map(line));
        if let Some(profit) = books.profit(years_ago) {
            rows.push(("Left over".to_string(), profit));
        }
        rows
    }
}

/// A company's name as short as a button takes it: without the word all of them have, and
/// both towns cut where they are long.
pub(super) fn shortened(name: &str) -> String {
    const ROOM: usize = 16;
    let name = name.strip_suffix(" Railway").unwrap_or(name);
    if name.chars().count() <= ROOM {
        return name.to_string();
    }
    let cut = |part: &str, most: usize| match part.chars().count() > most {
        true => format!(
            "{}.",
            part.chars().take(most - 1).collect::<String>().trim_end()
        ),
        false => part.to_string(),
    };
    match name.split_once(" & ") {
        Some((from, to)) => format!("{} & {}", cut(from, 7), cut(to, 7)),
        None => cut(name, ROOM),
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
        Deal::BuySharesOf { .. } => "The shares are yours",
        Deal::SellSharesOf { .. } => "The shares are sold",
        Deal::OfferMerger { .. } => "The shareholders voted",
        Deal::BuyRailway { .. } => "The railway is yours",
        Deal::TakeOver { .. } => "The shareholders voted",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_fits_a_button() {
        assert_eq!(shortened("Bath & Cardiff Railway"), "Bath & Cardiff");
        let long = "Middlesbrough & Newcastle upon Tyne Railway";
        assert_eq!(shortened(long), "Middle. & Newcas.");
        assert_eq!(shortened("Atlantic & Southern"), "Atlant. & Southe.");
    }

    #[test]
    fn numbers_are_written_as_people_write_them() {
        assert_eq!(count(20_000), "20,000");
        assert_eq!(count(1_000), "1,000");
        assert_eq!(cents(125), "$1.25");
        assert_eq!(cents(5), "$0.05");
        assert_eq!(percent(0.11), "11%");
    }
}
