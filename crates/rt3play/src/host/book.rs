//! The ledger's other pages (#653, `docs/evidence/ledger-v1.md`): what a company has and
//! owes, what its shares stood for, the industries, the cargoes, and who owns how much.

use rt3_kit::companies::{Finance, Line, LEDGER_YEARS};
use rt3_kit::typed::plain_name;

use super::bank::shortened;
use super::cargo::number;
use super::{money, SessionHost};
use crate::railway::{LedgerCell, LedgerLine, LedgerLists};

fn head(above: &str, below: &str) -> [String; 2] {
    [above.to_string(), below.to_string()]
}

fn words(words: impl Into<String>) -> LedgerCell {
    LedgerCell {
        words: words.into(),
        value: None,
    }
}

fn whole(sum: f64) -> LedgerCell {
    number(Some(sum), money)
}

impl SessionHost {
    /// Tells the host which company the open page of the ledger is of.
    pub fn read_ledger_of(&mut self, company: Option<u32>) {
        self.ledger_of = company;
    }

    /// The books and the name of that company, and its share price now.
    fn books_of_the_page(&self) -> Option<(String, Finance, Option<i64>)> {
        let session = &self.session;
        let Some(company) = self.ledger_of else {
            return Some((
                "Your company".to_string(),
                session.books()?,
                session.share_price(),
            ));
        };
        let one = self.rival(company)?;
        Some((
            one.name.to_string(),
            one.books.clone(),
            Some(one.share_price),
        ))
    }

    /// What the company had and owed at the end of each year, and has now.
    pub(super) fn balance_book(&self) -> LedgerLists {
        let year = self.session.date().map(|date| date.year as u16);
        let (Some((title, books, _)), Some(year)) = (self.books_of_the_page(), year) else {
            return LedgerLists {
                none: "There are no books in this game.".to_string(),
                ..LedgerLists::default()
            };
        };
        let lines = [
            Line::Cash,
            Line::Track,
            Line::Stations,
            Line::Trains,
            Line::IndustryBuildings,
        ];
        let since = usize::from(year.saturating_sub(books.founded_year));
        let line = |ago: usize| {
            let when = match ago {
                0 => "Now".to_string(),
                ago => (usize::from(year) - ago).to_string(),
            };
            let when = LedgerCell {
                words: when,
                value: Some((usize::from(year) - ago) as f64),
            };
            let has = lines.map(|line| whole(books.line(line, ago).unwrap_or(0.0)));
            // As it stands in the books: less than nothing.
            let owes = books.line(Line::Bonds, ago).unwrap_or(0.0);
            let worth = books.book_value(ago).unwrap_or(0.0);
            let cells = std::iter::once(when).chain(has);
            LedgerLine {
                id: ago,
                picture: None,
                cells: cells.chain([whole(owes), whole(worth)]).collect(),
            }
        };
        LedgerLists {
            title,
            heads: vec![
                head("End of", "the year"),
                head("", "Cash"),
                head("", "Track"),
                head("", "Stations"),
                head("", "Trains"),
                head("", "Industry"),
                head("", "Bonds"),
                head("Worth", "in all"),
            ],
            lines: (0..=since.min(LEDGER_YEARS - 1)).map(line).collect(),
            ..LedgerLists::default()
        }
    }

    /// What one share of the company stood for in each year that is over, as numbers and as
    /// curves.
    pub(super) fn share_book(&self) -> LedgerLists {
        let year = self.session.date().map(|date| date.year as u16);
        let (Some((title, books, price)), Some(year)) = (self.books_of_the_page(), year) else {
            return LedgerLists {
                none: "There are no shares in this game.".to_string(),
                ..LedgerLists::default()
            };
        };
        let title = match price {
            Some(price) if price > 0 => format!("{title}: ${price} a share now"),
            _ => title,
        };
        let years = 1..LEDGER_YEARS;
        let years: Vec<(usize, [f64; 5])> = years
            .map_while(|ago| Some((ago, books.a_share_in(ago, year)?)))
            .collect();
        let curve = |nth: usize| {
            let curve = years.iter().rev().map(|(_, share)| share[nth]).collect();
            (nth + 1, curve)
        };
        let line = |(ago, share): &(usize, [f64; 5])| {
            let when = usize::from(year) - ago;
            let when = LedgerCell {
                words: when.to_string(),
                value: Some(when as f64),
            };
            let share = share.map(|sum| number(Some(sum), dollars));
            LedgerLine {
                id: *ago,
                picture: None,
                cells: std::iter::once(when).chain(share).collect(),
            }
        };
        LedgerLists {
            title,
            heads: vec![
                head("", "Year"),
                head("", "Price"),
                head("Book", "value"),
                head("", "Revenue"),
                head("", "Profit"),
                head("", "Dividend"),
            ],
            lines: years.iter().map(line).collect(),
            none: "No year is over yet.".to_string(),
            curves: (0..5).map(curve).collect(),
        }
    }

    /// The industries of the player's company.
    pub(super) fn industry_book(&self) -> LedgerLists {
        let all = self.session.industries().into_iter();
        let own = all.filter(|one| one.owned.is_some());
        let lines = own.map(|one| LedgerLine {
            id: one.works,
            picture: None,
            cells: vec![
                words(one.label.clone()),
                words(self.town_by(one.at)),
                number(Some(f64::from(one.books.built)), |year| {
                    format!("{year:.0}")
                }),
                whole(one.books.profit(0)),
                whole(one.books.profit(1)),
                number(one.owned, money),
            ],
        });
        LedgerLists {
            heads: vec![
                head("", "Type"),
                head("", "Near"),
                head("Year", "built"),
                head("Profit", "this year"),
                head("Profit", "last year"),
                head("In the", "books"),
            ],
            lines: lines.collect(),
            none: "Your company owns no industry.".to_string(),
            ..LedgerLists::default()
        }
    }

    /// The town nearest to a place.
    fn town_by(&self, at: client_core::WorldPoint) -> String {
        let away = |place: &&engine::session::Place| engine::track::distance(place.at, at);
        let near = self.session.places().iter();
        let near = near.min_by(|a, b| away(a).total_cmp(&away(b)));
        near.map_or(String::new(), |place| place.name.clone())
    }

    /// Every cargo of the map: worked out once a month.
    pub(super) fn cargo_book(&self) -> LedgerLists {
        let month = self.session.month();
        let mut kept = self.cargo_book.borrow_mut();
        if let Some((_, lists)) = kept.as_ref().filter(|(at, _)| *at == month) {
            return lists.clone();
        }
        let names = self.cargo_names();
        let line = |(id, name): (usize, String)| {
            let map = self.session.cargo_map(Some(&name))?;
            let loads: f32 = map.loads.iter().sum();
            let dry = map
                .prices
                .iter()
                .zip(&map.water)
                .filter(|(_, water)| !**water);
            let prices: Vec<f64> = dry.map(|(price, _)| f64::from(*price)).collect();
            let some = prices.iter().any(|price| *price > 0.0).then_some(&prices);
            let mean = some.map(|all| all.iter().sum::<f64>() / all.len() as f64);
            let most = some.map(|all| all.iter().copied().fold(0.0, f64::max));
            let near = map.dearest.filter(|_| most.is_some()).map(|cell| {
                let (x, z) = map.centre(cell);
                self.town_by([x, z].map(|part| part * engine::track::TERRAIN_CELL_UNITS))
            });
            let period = rt3_kit::events::kind::Period::YearToDate;
            let hauled = self.session.hauled(Some(name.as_bytes()), period);
            Some(LedgerLine {
                id,
                picture: None,
                cells: vec![
                    words(plain_name(&name)),
                    number(Some(f64::from(loads)), |loads| format!("{loads:.0}")),
                    number(mean, money),
                    number(most, money),
                    words(near.unwrap_or_else(|| "-".to_string())),
                    number(hauled, |loads| format!("{loads:.1}")),
                ],
            })
        };
        let lists = LedgerLists {
            heads: vec![
                head("", "Cargo"),
                head("Loads", "that lie"),
                head("A load is", "worth"),
                head("", "at most"),
                head("", "near"),
                head("You hauled", "this year"),
            ],
            lines: names.into_iter().enumerate().filter_map(line).collect(),
            none: "No cargo is traded on this map.".to_string(),
            ..LedgerLists::default()
        };
        *kept = Some((month, lists.clone()));
        lists
    }

    /// Who owns how much.
    pub(super) fn player_book(&self) -> LedgerLists {
        let all = self.session.everybody().into_iter();
        let lines = all.enumerate().map(|(id, one)| {
            let rival = one.runs.and_then(|company| self.rival(company));
            let name = match (&rival, one.player) {
                (_, None) => "You".to_string(),
                (Some(rival), _) => self
                    .chairman(rival)
                    .unwrap_or_else(|| "A chairman".to_string()),
                (None, _) => "Somebody else".to_string(),
            };
            let runs = match (&rival, one.player) {
                (_, None) => "Your company".to_string(),
                (Some(rival), _) => shortened(rival.name),
                (None, _) => "-".to_string(),
            };
            let [cash, shares] = [one.cash, one.shares].map(|sum| sum as f64);
            LedgerLine {
                id,
                picture: None,
                cells: vec![
                    words(name),
                    words(runs),
                    whole(cash),
                    whole(shares),
                    whole(cash + shares),
                ],
            }
        });
        LedgerLists {
            heads: vec![
                head("", "Name"),
                head("", "Runs"),
                head("", "Cash"),
                head("", "Shares"),
                head("Both", "together"),
            ],
            lines: lines.collect(),
            none: "Nobody deals in shares in this game.".to_string(),
            ..LedgerLists::default()
        }
    }
}

/// What a share stood for, in dollars and cents where it is little.
fn dollars(sum: f64) -> String {
    let sign = if sum < 0.0 { "-" } else { "" };
    match sum.abs() {
        sum if sum < 9.995 => format!("{sign}${sum:.2}"),
        sum => format!("{sign}${sum:.0}"),
    }
}
