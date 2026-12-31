//! The stock market (#764): the player's own money, a row for every company with what its
//! shares cost and how many the player has, and one company closely, with what its shares stood
//! for year by year and who has most of them. A click buys or sells at once, as in the
//! original; what costs more than money is asked first.

use engine::money::{Deal, Quote};

use super::{count, money, SessionHost};
use crate::railway::{MarketRow, MarketView};

/// How many times a click with the shift key deals.
pub const MANY: usize = 5;

/// What became of a click on *Buy* or *Sell*.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Traded {
    /// It is done, in words.
    Done(String),
    /// It cannot be, or it means more than its price: the question before it says so.
    Asks(Deal),
}

impl SessionHost {
    /// The market with a company looked at closely.
    pub(super) fn market_view(&self, shown: Option<u32>) -> Option<MarketView> {
        let session = &self.session;
        let (purse, bars) = (session.purse()?, session.bars()?);
        let price = session.share_price()?;
        let able = |deal: Deal| !bars.trading && session.quote(deal).is_ok();
        let mut rows = vec![MarketRow {
            company: None,
            name: "Your company".to_string(),
            price,
            held: purse.shares,
            buys: able(self.next_deal(None, true)),
            sells: able(self.next_deal(None, false)),
        }];
        let others = session.rivals();
        if session.deals_in_others() {
            let there = others.iter().filter(|one| one.ended.is_none());
            rows.extend(there.map(|one| MarketRow {
                company: Some(one.id),
                name: one.name.to_string(),
                price: one.share_price,
                held: session.shares_of(one.id),
                buys: able(self.next_deal(Some(one.id), true)),
                sells: able(self.next_deal(Some(one.id), false)),
            }));
        }
        // One that was wound up while it was looked at gives way to the player's own.
        let shown = shown.filter(|shown| rows.iter().any(|row| row.company == Some(*shown)));
        let row = rows.iter().find(|row| row.company == shown)?;
        let books = match shown {
            None => session.books()?,
            Some(id) => others.iter().find(|one| one.id == id)?.books.clone(),
        };
        let date = session.date()?;
        let all = i64::from(books.shares);
        let years: Vec<(i32, [f64; 5])> = (1..rt3_kit::companies::LEDGER_YEARS)
            .map_while(|ago| {
                let share = books.a_share_in(ago, date.year as u16)?;
                Some((date.year as i32 - ago as i32, share))
            })
            .collect();
        let part = |sum: Option<f64>| sum.unwrap_or(0.0) / all.max(1) as f64;
        let last = years.first().map(|(_, share)| *share);
        let figures = [
            row.price as f64,
            books.book_value_per_share(0).unwrap_or(0.0),
            last.map_or_else(|| part(books.revenue(0)), |share| share[2]),
            last.map_or_else(|| part(books.profit(0)), |share| share[3]),
            f64::from(books.dividend_rate),
        ];
        let (players, mut public) = session.players_with(shown.unwrap_or(session.own_number()));
        let name = |player: Option<i32>| {
            let Some(player) = player else {
                return "You".to_string();
            };
            // Under the name that they have in the other windows.
            let runs = others.iter().find(|one| one.player == Some(player));
            let name = runs.and_then(|one| self.chairman(one));
            name.unwrap_or_else(|| "A chairman".to_string())
        };
        let players = players.into_iter();
        let mut holders: Vec<(String, i64)> =
            players.map(|(player, held)| (name(player), held)).collect();
        if holders.is_empty() && shown.is_none() {
            holders.extend((purse.shares > 0).then(|| ("You".to_string(), purse.shares)));
            public = all - purse.shares;
        }
        let power = session.purchasing_power()?;
        let stock = rows.iter().map(|row| row.held * row.price).sum();
        let (words, presses) = if purse.called.is_some() {
            let words = format!(
                "Your broker wants {} back by the end of next month. Sell shares, or the broker \
                 does it for you.",
                money(-power as f64)
            );
            (words, true)
        } else if bars.trading {
            let words = "This scenario lets nobody buy or sell shares.".to_string();
            (words, false)
        } else {
            (String::new(), false)
        };
        Some(MarketView {
            cash: purse.cash,
            stock,
            power: power.max(0),
            words,
            presses,
            title: row.name.clone(),
            shown,
            year: years.first().map(|(year, _)| *year),
            figures,
            years: years.into_iter().rev().collect(),
            gone: (f64::from(date.month) - 1.0) / 12.0,
            holders,
            public,
            rows,
        })
    }

    /// What the next click on *Buy* or *Sell* is for: as many shares as change hands at once.
    fn next_deal(&self, company: Option<u32>, buys: bool) -> Deal {
        let session = &self.session;
        match (company, buys) {
            (None, true) => Deal::BuyShares(session.lot_to_buy()),
            (None, false) => {
                let (lot, held) = session
                    .purse()
                    .map_or((0, 0), |one| (one.lot(), one.shares));
                Deal::SellShares(lot.min(held))
            }
            (Some(company), true) => Deal::BuySharesOf {
                company,
                shares: session.lot_to_buy_of(company),
            },
            (Some(company), false) => Deal::SellSharesOf {
                company,
                shares: session.lot_to_sell_of(company),
            },
        }
    }

    /// Whether a deal means more than its price: the first that is paid with borrowed money,
    /// and the first sale of shares that the player does not have.
    fn means_more(&self, quote: &Quote) -> bool {
        let purse = self.session.purse();
        let borrows = quote.margin && purse.is_some_and(|purse| purse.cash >= 0);
        let short = match quote.deal {
            Deal::SellSharesOf { company, .. } => self.session.shares_of(company) == 0,
            _ => false,
        };
        borrows || short
    }

    /// Buys or sells so many times in a row, each at the price that the one before left, until
    /// one cannot be made or is to be asked about.
    pub fn trade(&mut self, company: Option<u32>, buys: bool, times: usize) -> Traded {
        let (mut shares, mut sum) = (0, 0);
        for _ in 0..times {
            let deal = self.next_deal(company, buys);
            let quote = self.session.quote(deal).ok();
            let quote = quote.filter(|quote| !self.means_more(quote));
            let made = quote.filter(|_| self.make_deal(deal).is_ok());
            let Some(quote) = made else {
                if shares == 0 {
                    return Traded::Asks(deal);
                }
                break;
            };
            shares += quote.shares;
            sum += quote.sum;
        }
        let did = if buys { "Bought" } else { "Sold" };
        let each = sum / shares.max(1);
        Traded::Done(format!("{did} {} shares at about ${each}", count(shares)))
    }
}
