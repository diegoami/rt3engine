//! The ledger's other pages (#653, `docs/evidence/ledger-v1.md`): what a company has and
//! owes, what its shares stood for, the industries, the cargoes, and who owns how much.

use engine::session::Haulage;
use rt3_kit::companies::{Finance, Line, LEDGER_YEARS};
use rt3_kit::typed::plain_name;

use super::bank::shortened;
use super::cargo::number;
use super::{money, SessionHost};
use crate::railway::{LedgerCell, LedgerLine, LedgerLists, LedgerPicture};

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

/// A count without its fraction, which the original cuts too, with commas at the thousands.
fn thousands(number: f64) -> String {
    let number = number.trunc();
    let digits = format!("{:.0}", number.abs());
    let mut out = String::new();
    for (nth, digit) in digits.chars().enumerate() {
        if nth > 0 && (digits.len() - nth) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    match number <= -0.5 {
        true => format!("-{out}"),
        false => out,
    }
}

/// What came in for each load a mile, cut as there; nothing where none went.
fn per(paid: f64, miles: f64) -> String {
    match miles >= 0.5 {
        true => format!("${:.0}", (paid / miles).trunc()),
        false => "-".to_string(),
    }
}

/// The headings of a table by the year.
fn heads_of(years: &[(usize, i32)], last: Option<&str>) -> Vec<[String; 2]> {
    let years = years.iter().map(|(_, year)| head("", &year.to_string()));
    let last = last.map(|words| head("", words));
    std::iter::once(head("", ""))
        .chain(years)
        .chain(last)
        .collect()
}

fn lines_of(rows: Vec<Vec<LedgerCell>>) -> Vec<LedgerLine> {
    let rows = rows.into_iter().enumerate();
    rows.map(|(id, cells)| LedgerLine {
        id,
        picture: None,
        cells,
    })
    .collect()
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

    /// The years a table has: this one and two before it, as far as the company is that old.
    fn years_of_a_table(&self) -> Vec<(usize, i32)> {
        let now = self.session.date().map(|date| date.year as i32);
        let founded = self.session.books().map(|books| books.founded_year);
        let (Some(now), Some(founded)) = (now, founded) else {
            return Vec::new();
        };
        let years = (0..3).map(|ago| (ago, now - ago as i32));
        years
            .filter(|(ago, year)| *ago == 0 || *year >= i32::from(founded))
            .collect()
    }

    /// The year so far, with the two before, and in a line what the investors say.
    pub(super) fn overview_book(&self) -> LedgerLists {
        let session = &self.session;
        let years = self.years_of_a_table();
        let Some(books) = session.books().filter(|_| !years.is_empty()) else {
            return LedgerLists {
                none: "There are no books in this game.".to_string(),
                ..LedgerLists::default()
            };
        };
        let row = |name: &str, of: &dyn Fn(usize, i32) -> String| {
            let figures = years.iter().map(|(ago, year)| words(of(*ago, *year)));
            std::iter::once(words(name)).chain(figures).collect()
        };
        let known = |sum: Option<f64>, say: fn(f64) -> String| sum.map_or("-".to_string(), say);
        let miles = |year: i32| session.haulage(Some(year)).miles.iter().sum::<f64>();
        let rows: Vec<Vec<LedgerCell>> = vec![
            row("Revenue", &|ago, _| known(books.revenue(ago), money)),
            row("Profit", &|ago, _| known(books.profit(ago), money)),
            row("Load miles", &|_, year| thousands(miles(year))),
            row("Revenue a load mile", &|ago, year| {
                per(books.revenue(ago).unwrap_or(0.0), miles(year))
            }),
            row("Cash at its end", &|ago, _| {
                known(books.line(Line::Cash, ago), money)
            }),
            row("What it owed", &|ago, _| {
                known(books.line(Line::Bonds, ago).map(|sum| -sum), money)
            }),
        ];
        // `0x00429159`: thirteen words from the performance.
        const SAY: [&str; 13] = [
            "utterly outraged at",
            "outraged at",
            "quite fed up with",
            "fed up with",
            "highly annoyed with",
            "annoyed with",
            "neutral about",
            "somewhat pleased with",
            "pleased with",
            "very pleased with",
            "excited about",
            "highly excited about",
            "ecstatic about",
        ];
        const ECONOMY: [&str; 5] = ["Depression", "Recession", "Normal", "Prosperity", "Booming"];
        let grade = ((books.performance + 58) / 9).clamp(0, 12) as usize;
        let economy = session
            .economy_state()
            .and_then(|state| ECONOMY.get(state))
            .map_or(String::new(), |state| format!(" Economy: {state}."));
        let salary = match books.chairman_salary {
            0 => String::new(),
            salary => format!(" Your salary: {}.", money(f64::from(salary))),
        };
        LedgerLists {
            title: format!("Investors are {} you.{economy}{salary}", SAY[grade]),
            heads: heads_of(&years, None),
            lines: lines_of(rows),
            ..LedgerLists::default()
        }
    }

    /// What the trains did, as the original's haulage report has it.
    pub(super) fn haulage_book(&self) -> LedgerLists {
        let session = &self.session;
        let years = self.years_of_a_table();
        let Some(books) = session.books().filter(|_| !years.is_empty()) else {
            return LedgerLists {
                none: "There are no books in this game.".to_string(),
                ..LedgerLists::default()
            };
        };
        let kinds = [Line::ExpressRevenue, Line::FreightRevenue];
        // What came in in all, and of it for what travels and for goods.
        let mut of: Vec<(Haulage, [f64; 3])> = Vec::new();
        for (ago, year) in &years {
            let [a, b] = kinds.map(|line| books.line(line, *ago).unwrap_or(0.0));
            let all = books.revenue(*ago).unwrap_or(0.0);
            of.push((session.haulage(Some(*year)), [all, a, b]));
        }
        let [a, b] = kinds.map(|line| books.line_lifetime(line));
        let others = [Line::IndustryProfits, Line::MiscRevenue];
        let others = others.map(|line| books.line_lifetime(line));
        let all = a + b + others[0] + others[1];
        of.push((session.haulage(None), [all, a, b]));
        let row = |name: &str, say: &dyn Fn(&Haulage, [f64; 3]) -> String| {
            let figures = of.iter().map(|(did, paid)| words(say(did, *paid)));
            std::iter::once(words(name)).chain(figures).collect()
        };
        let sum = |both: [f64; 2]| both[0] + both[1];
        let mut rows: Vec<Vec<LedgerCell>> = vec![
            row("Loads", &|did, _| thousands(sum(did.loads))),
            row("Load miles", &|did, _| thousands(sum(did.miles))),
            row("Revenue", &|_, came| money(came[0])),
            row("a load mile", &|did, came| per(came[0], sum(did.miles))),
        ];
        for (kind, name) in ["Passengers and mail", "Goods"].into_iter().enumerate() {
            rows.push(row(name, &|_, came| money(came[kind + 1])));
            rows.push(row("a load mile", &|did, came| {
                per(came[kind + 1], did.miles[kind])
            }));
        }
        rows.push(row("Breakdowns", &|did, _| thousands(did.breakdowns)));
        rows.push(row("Crashes", &|did, _| thousands(did.crashes)));
        // These are known as they are now.
        let now = |name: &str, figure: String| {
            let mut cells = vec![words(name), words(figure)];
            cells.resize(of.len() + 1, words("-"));
            cells
        };
        rows.push(now("Trains", session.trains().len().to_string()));
        let miles = session.track_count(None).pieces / 2;
        rows.push(now("Miles of track", thousands(miles as f64)));
        LedgerLists {
            heads: heads_of(&years, Some("In all")),
            lines: lines_of(rows),
            ..LedgerLists::default()
        }
    }

    /// All companies there are: what came in this year, what was left, cash and track.
    pub(super) fn company_book(&self) -> LedgerLists {
        let session = &self.session;
        let line = |id: usize, whose: Option<u32>, name: String, books: &Finance, miles: usize| {
            LedgerLine {
                id,
                picture: Some(LedgerPicture::Emblem(whose)),
                cells: vec![
                    words(name),
                    number(books.revenue(0), money),
                    number(books.profit(0), money),
                    whole(books.cash()),
                    number(Some(miles as f64), thousands),
                ],
            }
        };
        let own = session.books().map(|books| {
            let miles = session.track_count(None).pieces / 2;
            line(0, None, "Your company".to_string(), &books, miles)
        });
        let others = session.rivals().into_iter();
        let others = others.filter(|one| one.ended.is_none());
        let others = others.enumerate().map(|(nth, one)| {
            let name = shortened(one.name);
            // Cut as the original does, where others count half a mile as one.
            let mut railways = session.others().iter();
            let railway = railways.find(|railway| railway.company == one.id);
            let miles = railway.map_or(one.miles, |railway| railway.count().pieces / 2);
            line(nth + 1, Some(one.id), name, &one.books, miles)
        });
        LedgerLists {
            heads: vec![
                head("", "Company"),
                head("", "Revenue"),
                head("", "Profit"),
                head("", "Cash"),
                head("Miles of", "track"),
            ],
            lines: own.into_iter().chain(others).collect(),
            none: "There are no books in this game.".to_string(),
            ..LedgerLists::default()
        }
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
        let rules = self.session.industry_rules();
        let lines = own.map(|one| LedgerLine {
            id: one.works,
            picture: rules
                .and_then(|rules| rules.get(&one.kind))
                .map(|kind| LedgerPicture::Building(kind.model.clone())),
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
                picture: Some(LedgerPicture::Cargo(plain_name(&name).to_string())),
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
