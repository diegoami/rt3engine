//! What the window says of passengers, mail and troops, of what a train takes on, and
//! of what the cargo brought by the year (#399).

use engine::carriage::{CarChoice, CargoChoice, CargoLine, Takings, Travellers, MOST_CARS};
use engine::session::BuiltStation;
use rt3_kit::typed::plain_name;

use super::{money, short_label, SessionHost};
use crate::railway::{
    ChoicePlace, ChoiceView, LedgerCell, LedgerLine, LedgerLists, LedgerPage, LedgerRow,
};
use client_core::Tool;

/// The least of a cargo that a table lists, in loads.
const LEAST_LOAD: f64 = 0.1;

fn cars(count: usize) -> String {
    match count {
        1 => "1 car".to_string(),
        count => format!("{count} cars"),
    }
}

/// A choice in the window's words.
fn taken(choice: &CargoChoice) -> String {
    match choice {
        CargoChoice::AsItComes => "any cargo".to_string(),
        CargoChoice::Goods => "any freight".to_string(),
        CargoChoice::Express => "passengers, mail and troops".to_string(),
        CargoChoice::Named(names) => {
            let names: Vec<&str> = names.iter().map(|name| plain_name(name)).collect();
            names.join(", ").to_lowercase()
        }
        CargoChoice::Cars(cars) if cars.is_empty() => "nothing".to_string(),
        CargoChoice::Cars(all) => {
            // So many of each, in the order they stand.
            let mut counted: Vec<(String, usize)> = Vec::new();
            for car in all {
                let name = match car {
                    CarChoice::Any => "any cargo".to_string(),
                    CarChoice::Goods => "any freight".to_string(),
                    CarChoice::Express => "any express".to_string(),
                    CarChoice::One(name) => plain_name(name).to_lowercase(),
                };
                match counted.iter_mut().find(|one| one.0 == name) {
                    Some(one) => one.1 += 1,
                    None => counted.push((name, 1)),
                }
            }
            let each = counted.iter();
            let each: Vec<String> = each
                .map(|(name, count)| format!("{count} {name}"))
                .collect();
            each.join(", ")
        }
    }
}

impl SessionHost {
    /// What the train the window is on can be told to take on: the one the train
    /// window gives stops, or the one its pane is about. `None` where trains carry
    /// goods alone.
    pub(super) fn choice_view(&self) -> Option<ChoiceView> {
        let session = &self.session;
        if !session.has_express() {
            return None;
        }
        let tool = &self.core;
        let shown = match tool.tool() {
            Tool::Train => tool.train().picked(),
            _ => self.player_train(),
        };
        let trains = session.trains();
        let train = trains.iter().find(|train| Some(train.id) == shown)?;
        let choices = train.choices?;
        let stops = train.route.map(|(_, schedule)| schedule.stops.as_slice());
        // The stops it is being given, else those it has.
        let mut all: Vec<usize> = match tool.train().stops() {
            [] => {
                let stops = stops.unwrap_or_default().iter();
                stops.map(|stop| stop.station.slot).collect()
            }
            draft => draft.to_vec(),
        };
        all.sort_unstable();
        all.dedup();
        let waits = |stations: &[usize]| {
            let there = stations.iter().flat_map(|id| self.waiting(*id));
            (self.choosing && !stations.is_empty()).then(|| there.collect())
        };
        // From each stop to the next, and what is taken on there.
        let ways: Vec<(usize, usize, &str)> = stops
            .unwrap_or_default()
            .windows(2)
            .map(|way| {
                let [from, to] = [&way[0].station, &way[1].station];
                (from.slot, to.slot, to.label.as_str())
            })
            .collect();
        let loses = |choice: &CargoChoice, of: &dyn Fn(usize) -> bool| {
            let name = choice.only().filter(|_| session.takes_at_a_loss(choice))?;
            let mut own = ways.iter().filter(|(from, ..)| of(*from));
            let lost = own.find_map(|(from, to, label)| {
                let sum = session.would_lose(choice, *from, *to)?;
                Some(format!(
                    "{} alone loses {} a load to {}.",
                    plain_name(name),
                    money(sum),
                    short_label(label)
                ))
            });
            Some(lost.unwrap_or_else(|| "One name alone is taken at any price.".to_string()))
        };
        let own = train.consist.car_count();
        let mut places = vec![ChoicePlace {
            station: None,
            name: "at every stop".to_string(),
            choice: choices.all.clone(),
            waits: waits(&all),
            loses: loses(&choices.all, &|from| !choices.at.contains_key(&from)),
            least: train.least.map_or(0, |least| least.all),
            most: match &choices.all {
                CargoChoice::Cars(cars) => cars.len(),
                _ => choices.most.all.unwrap_or(own),
            }
            .min(MOST_CARS - choices.extra.all.count()),
            extras: choices.extra.all,
        }];
        for stop in stops.unwrap_or_default() {
            let station = Some(stop.station.slot);
            if places.iter().all(|place| place.station != station) {
                places.push(ChoicePlace {
                    station,
                    name: format!("at {}", self.short_name(&stop.station.label)),
                    choice: choices.at(stop.station.slot).clone(),
                    waits: waits(&[stop.station.slot]),
                    loses: loses(choices.at(stop.station.slot), &|from| Some(from) == station),
                    least: train.least.map_or(0, |least| least.at(stop.station.slot)),
                    most: choices.cars_at(stop.station.slot, own),
                    extras: choices.extra.at(stop.station.slot),
                });
            }
        }
        let freight = session.freight()?;
        let traded = freight.map().cargo.iter().enumerate();
        let traded = traded.filter(|(index, _)| freight.is_traded(*index));
        Some(ChoiceView {
            train: train.id,
            places,
            cargo: traded.map(|(_, cargo)| cargo.name.clone()).collect(),
            counts: train.least.is_some(),
        })
    }

    /// Tells the host whether the choice of cargo is open: what waits is read only then.
    pub fn read_choice(&mut self, open: bool) {
        self.choosing = open;
    }

    /// The cargoes a train finds at a station now: what its table lists.
    fn waiting(&self, id: usize) -> Vec<String> {
        let goods = self.session.goods(id).into_iter();
        let goods = goods.filter(|one| one.loads >= LEAST_LOAD);
        let mut names: Vec<String> = goods.map(|one| one.cargo).collect();
        if let Some(station) = self.session.any_station(id) {
            let (led, _) = self.travellers_of(station);
            let led = led.into_iter().filter(|one| one.loads >= LEAST_LOAD);
            names.extend(led.map(|one| one.cargo));
        }
        names
    }

    /// What the train was told to take on; `None` where it was told nothing.
    pub(super) fn takes(&self) -> Option<String> {
        let train = self.train()?;
        let least = train.least.filter(|one| **one != Default::default());
        let choices = train.choices?;
        if *choices == Default::default() && least.is_none() {
            return None;
        }
        let mut words = format!("Takes {}", taken(&choices.all));
        for (id, choice) in &choices.at {
            if let Some(station) = self.session.any_station(*id) {
                let name = self.short_name(&station.label);
                words.push_str(&format!("; at {name} {}", taken(choice)));
            }
        }
        if let Some(all) = choices.most.all {
            words.push_str(&format!("; {} at most", cars(all)));
        }
        for (id, count) in &choices.most.at {
            if let Some(station) = self.session.any_station(*id) {
                let name = self.short_name(&station.label);
                words.push_str(&format!("; {} at most at {name}", cars(*count)));
            }
        }
        let extra = &choices.extra;
        for (extras, id) in std::iter::once((extra.all, None))
            .chain(extra.at.iter().map(|(id, extras)| (*extras, Some(*id))))
        {
            let what = match (extras.caboose, extras.dining) {
                (true, true) => "a caboose and a dining car",
                (true, false) => "a caboose",
                (false, true) => "a dining car",
                (false, false) if id.is_none() => continue,
                (false, false) => "neither caboose nor dining car",
            };
            let station = id.and_then(|id| self.session.any_station(id));
            let at = station.map_or(String::new(), |station| {
                format!(" at {}", self.short_name(&station.label))
            });
            words.push_str(&format!("; {what}{at}"));
        }
        if let Some(least) = least {
            if least.all > 0 {
                words.push_str(&format!("; leaves with {} or more", cars(least.all)));
            }
            for (id, count) in &least.at {
                if let Some(station) = self.session.any_station(*id) {
                    let name = self.short_name(&station.label);
                    let count = match count {
                        0 => "what it has".to_string(),
                        count => format!("{} or more", cars(*count)),
                    };
                    words.push_str(&format!("; leaves {name} with {count}"));
                }
            }
        }
        Some(words)
    }

    /// Tells the host which page of the ledger is open: it is read only then.
    pub fn read_ledger(&mut self, open: Option<LedgerPage>) {
        self.ledger = open;
    }

    /// The list of the open page, in the order in which the company came to its rows.
    pub(super) fn ledger_lists(&self) -> LedgerLists {
        match self.ledger {
            Some(LedgerPage::Overview) => self.overview_book(),
            Some(LedgerPage::Haulage) => self.haulage_book(),
            Some(LedgerPage::Companies) => self.company_book(),
            Some(LedgerPage::Trains) => self.train_book(),
            Some(LedgerPage::Stations) => self.station_book(),
            Some(LedgerPage::Balance) => self.balance_book(),
            Some(LedgerPage::Shares) => self.share_book(),
            Some(LedgerPage::Industry) => self.industry_book(),
            Some(LedgerPage::Cargo) => self.cargo_book(),
            Some(LedgerPage::Players) => self.player_book(),
            _ => LedgerLists::default(),
        }
    }

    fn train_book(&self) -> LedgerLists {
        let session = &self.session;
        let year = session.date().map(|date| date.year as i32);
        let books = session.prices().is_some() && year.is_some();
        let years = year.map_or(["this year".to_string(), "last year".to_string()], |year| {
            [year.to_string(), (year - 1).to_string()]
        });
        let [this, last] = years;
        let head = |above: &str, below: &str| [above.to_string(), below.to_string()];
        let mut lists = LedgerLists {
            heads: vec![
                head("", "Type"),
                head("Years", "old"),
                head("", "Oil"),
                head("", "Water"),
                head("", "Sand"),
                head("Mean", "speed"),
                head("Profit", &this),
                head("Profit", &last),
                head("Profit", "in all"),
            ],
            lines: Vec::new(),
            ..LedgerLists::default()
        };
        for train in session.trains() {
            let haul = train.haul;
            let part =
                |part: f64| number(Some((part * 100.0).floor()), |part| format!("{part:.0}%"));
            let none = || number(None, |_| String::new());
            let stores = match haul {
                Some(haul) => [haul.oil, haul.water, haul.sand].map(part),
                None => [none(), none(), none()],
            };
            let old = haul
                .zip(year)
                .map(|(haul, year)| f64::from((year - haul.bought).max(0)));
            let speed = train.mean_speed;
            let profit = train.operating.map(|one| one.profit());
            let (before, all) = train.profits.unzip();
            let paid = |sum: Option<f64>| number(sum.filter(|_| books), money);
            let [oil, water, sand] = stores;
            let title = self.engine_title(&train.consist.locomotive);
            lists.lines.push(LedgerLine {
                id: train.id,
                picture: Some(crate::railway::LedgerPicture::Engine(
                    train.consist.locomotive.clone(),
                )),
                cells: vec![
                    LedgerCell {
                        words: title,
                        value: None,
                    },
                    number(old, |old| format!("{old:.0}")),
                    oil,
                    water,
                    sand,
                    number(speed.map(f64::floor), |speed| format!("{speed:.0}")),
                    paid(profit),
                    paid(before.flatten()),
                    paid(all),
                ],
            });
        }
        lists
    }

    fn station_book(&self) -> LedgerLists {
        let session = &self.session;
        let head = |above: &str, below: &str| [above.to_string(), below.to_string()];
        let mut lists = LedgerLists {
            heads: vec![
                head("", "Name"),
                head("Year", "built"),
                head("Cargo", "out"),
                head("Cargo", "in"),
                head("Revenue", "out"),
                head("Revenue", "in"),
            ],
            lines: Vec::new(),
            ..LedgerLists::default()
        };
        for station in session.built_stations() {
            let went = session.traffic(station.id);
            let loads = |loads: Option<f64>| number(loads, |loads| format!("{loads:.0}"));
            lists.lines.push(LedgerLine {
                id: station.id,
                picture: None,
                cells: vec![
                    LedgerCell {
                        words: self.short_name(&station.label),
                        value: None,
                    },
                    number(station.built.map(f64::from), |year| format!("{year:.0}")),
                    loads(went.map(|went| went.out[0])),
                    loads(went.map(|went| went.into[0])),
                    number(went.map(|went| went.out[1]), money),
                    number(went.map(|went| went.into[1]), money),
                ],
            });
        }
        lists
    }

    /// What each year's cargo brought, the present year first.
    pub(super) fn ledger_rows(&self) -> Vec<LedgerRow> {
        if self.ledger != Some(LedgerPage::Accounts) {
            return Vec::new();
        }
        let now = self.session.date().map(|date| date.year as i32);
        let row = |head: bool, name: String, lines: &[&CargoLine]| LedgerRow {
            head,
            name,
            // The sum of nothing is less than nothing by its sign.
            loads: format!(
                "{:.1}",
                lines.iter().map(|line| line.loads).sum::<f64>() + 0.0
            ),
            dollars: money(lines.iter().map(|line| line.dollars).sum::<f64>() + 0.0),
        };
        let mut rows = Vec::new();
        let mut takings = self.session.takings();
        if let (Some(books), Some(now)) = (self.session.books(), now) {
            // The books have the years in which no train brought anything too.
            for year in i32::from(books.founded_year).max(now - 10)..=now {
                if takings.iter().all(|one| one.year != year) {
                    let lines = Vec::new();
                    takings.push(Takings { year, lines });
                }
            }
            takings.sort_by_key(|one| std::cmp::Reverse(one.year));
        }
        for year in takings {
            // What came in before the game was taken over from a save, which has it by kind only.
            let before = self.brought_before(year.year);
            let all: Vec<&CargoLine> = year.lines.iter().chain(&before).collect();
            let name = if Some(year.year) == now {
                format!("{} so far: loads, paid", year.year)
            } else {
                year.year.to_string()
            };
            rows.push(row(true, name, &all));
            let express = |line: &&&CargoLine| self.session.is_express(&line.cargo);
            let one = |line: &&CargoLine| row(false, plain_name(&line.cargo).to_string(), &[line]);
            let known: Vec<&CargoLine> = year.lines.iter().collect();
            rows.extend(before.iter().map(|line| LedgerRow {
                name: line.cargo.clone(),
                ..row(false, String::new(), &[line])
            }));
            rows.extend(known.iter().filter(express).map(one));
            let goods: Vec<&CargoLine> = known
                .iter()
                .filter(|line| !express(line))
                .copied()
                .collect();
            if goods.len() > 1 {
                rows.push(row(false, "All goods".to_string(), &goods));
            }
            rows.extend(goods.iter().map(one));
            let ago = now.and_then(|now| usize::try_from(now - year.year).ok());
            let freight = all.iter().map(|line| line.dollars).sum();
            let books = ago.map_or_else(Vec::new, |ago| self.book_rows(ago, freight));
            rows.extend(books.into_iter().map(|(name, sum)| LedgerRow {
                head: false,
                name,
                loads: String::new(),
                dollars: money(sum),
            }));
        }
        if rows.is_empty() {
            rows.push(LedgerRow {
                name: "No train has brought anything yet.".to_string(),
                ..LedgerRow::default()
            });
        }
        rows
    }

    /// What the trains were paid in a year before the game was taken over from a save.
    fn brought_before(&self, year: i32) -> Vec<CargoLine> {
        use rt3_kit::companies::{Hauled, Line};
        let Some((then, books)) = self.session.taken_over() else {
            return Vec::new();
        };
        let Ok(ago) = usize::try_from(then - year) else {
            return Vec::new();
        };
        let kinds = [
            ("Passengers and mail", Hauled::Express, Line::ExpressRevenue),
            ("Goods", Hauled::Goods, Line::FreightRevenue),
        ];
        let line = |(name, what, line): (&str, Hauled, Line)| {
            let dollars = books.line(line, ago)?;
            let [loads, _] = books.hauled(what, ago)?;
            Some(CargoLine {
                cargo: format!("{name}, before you came"),
                loads,
                dollars,
            })
        };
        let lines = kinds.into_iter().filter_map(line);
        lines.filter(|line| line.dollars.abs() >= 0.5).collect()
    }

    /// The passengers, mail and troops of a station: those whom track of the company's
    /// takes where they want to go, and the others.
    fn travellers_of(&self, station: &BuiltStation) -> (Vec<Travellers>, Vec<Travellers>) {
        let session = &self.session;
        let parts = session.station_parts();
        let chain = |id: usize| {
            let part = parts.iter().find(|(station, _)| *station == id);
            part.map(|(_, part)| *part)
        };
        let here = chain(station.id);
        let led =
            |one: &Travellers| here.is_some() && one.stations.iter().any(|end| chain(*end) == here);
        session.travellers(station.id).into_iter().partition(led)
    }

    /// The first of them as rows of the station's table, and a sentence about the others.
    pub(super) fn traveller_rows(&self, station: &BuiltStation) -> (Vec<[String; 4]>, String) {
        let (led, left) = self.travellers_of(station);
        let rows = led.iter().filter(|one| one.loads >= LEAST_LOAD).map(|one| {
            [
                plain_name(&one.cargo).to_string(),
                format!("{:.1}", one.loads),
                money(one.fare),
                format!("to {}", one.to),
            ]
        });
        let rows = rows.collect();
        let loads: f64 = left.iter().map(|one| one.loads).sum();
        if loads < 0.1 {
            return (rows, String::new());
        }
        // Where most of them want to go.
        let mut towns: Vec<(f64, &str)> = Vec::new();
        for one in &left {
            match towns.iter_mut().find(|(_, name)| *name == one.to) {
                Some(town) => town.0 += one.loads,
                None => towns.push((one.loads, &one.to)),
            }
        }
        towns.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(b.1)));
        let names: Vec<&str> = towns.iter().take(3).map(|(_, name)| *name).collect();
        let words = format!(
            "{loads:.1} loads of passengers and mail go where no line of yours leads, most to {}.",
            names.join(", ")
        );
        (rows, words)
    }
}

/// A figure in a list of the ledger; one that is not known is a dash.
pub(super) fn number(value: Option<f64>, words: impl Fn(f64) -> String) -> LedgerCell {
    LedgerCell {
        words: value.map_or_else(|| "-".to_string(), words),
        value,
    }
}
