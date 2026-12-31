//! What there was not a month ago (#764): locomotives on sale, kinds of industry, and what
//! industry takes in and makes.

use std::collections::{BTreeMap, BTreeSet};

use engine::market::Offer;
use engine::session::{Outcome, Trade};
use engine::track::SHOWN_GRADE;
use rt3_kit::typed::{plain_name, Power};

use super::{money, SessionHost};
use crate::novelty::{About, Novelty, Painting};

/// How it was when it was looked at last.
#[derive(Debug, Default)]
pub(super) struct Known {
    month: u32,
    year: Option<u32>,
    /// The locomotives on sale; `None` in a game that sells one kind.
    engines: Option<BTreeSet<String>>,
    /// The kinds of industry that ever stood while this window was open, with what they work
    /// from and to.
    trades: BTreeMap<String, Trade>,
    /// How many records of speed its trains had set.
    records: usize,
}

/// The names of some cargoes, as they stand in a sentence.
fn all_of(names: &[String]) -> String {
    let names = names.iter().map(|name| plain_name(name).to_lowercase());
    let names: Vec<String> = names.collect();
    match names.split_last() {
        None => String::new(),
        Some((last, [])) => last.clone(),
        Some((last, before)) => format!("{} and {last}", before.join(", ")),
    }
}

/// `makes steel from iron and coal`, `makes corn, and more of it with fertilizer`.
fn works(trade: &Trade) -> String {
    let ways: Vec<String> = trade.ways.iter().map(|way| all_of(way)).collect();
    let made = all_of(&trade.makes);
    match (ways.is_empty(), trade.unaided) {
        _ if trade.makes.is_empty() => format!("takes in {}", ways.join(", or ")),
        (true, _) => format!("makes {made}"),
        (_, true) => format!("makes {made}, and more of it with {}", ways.join(", or ")),
        _ => format!("makes {made} from {}", ways.join(", or from ")),
    }
}

/// `An auto plant`, `A steel mill`.
fn one_of(label: &str) -> String {
    let label = plain_name(label);
    let vowel = label.to_lowercase().starts_with(['a', 'e', 'i', 'o']);
    format!("{} {label}", if vowel { "An" } else { "A" })
}

/// Trade there is a shelf of many goods by the map's own book, which is no way of working.
fn is_a_shelf(kind: &str) -> bool {
    kind.starts_with("Port") || kind.starts_with("Warehouse")
}

impl SessionHost {
    /// What is new since this was asked last. The first time nothing is, and it is looked at
    /// once a month.
    pub fn new_things(&mut self) -> Vec<Novelty> {
        let month = self.session.month();
        if self
            .known
            .as_ref()
            .is_some_and(|known| known.month == month)
        {
            return self.new_records();
        }
        let year = self.session.date().map(|date| date.year);
        let offers = self.session.on_sale();
        let industries = self.session.industries();
        let mut trades = BTreeMap::new();
        for one in &industries {
            if !trades.contains_key(&one.kind) {
                trades.insert(one.kind.clone(), self.session.recipe_of(&one.kind));
            }
        }
        let names = |all: &Vec<Offer>| all.iter().map(|offer| offer.name.clone()).collect();
        let engines: Option<BTreeSet<String>> = offers.as_ref().map(names);
        let Some(before) = self.known.take() else {
            self.known = Some(Known {
                month,
                year,
                engines,
                trades,
                records: self.session.fames().len(),
            });
            return Vec::new();
        };
        let mut new = self.records_since(before.records);
        if let (Some(year), true) = (year, self.session.books().is_some()) {
            if before.year.is_some_and(|before| before < year) {
                new.push(Novelty {
                    about: About::Year(year as i32 - 1),
                    title: format!("The ledger of {}", year - 1),
                    painting: None,
                    words: Vec::new(),
                    figures: Vec::new(),
                    slower: 0,
                    on_sale: String::new(),
                });
            }
        }
        if let (Some(offers), Some(before)) = (&offers, &before.engines) {
            let fresh = offers.iter().filter(|offer| !before.contains(&offer.name));
            // An event of the map can allow many at once: one window tells of them, about
            // the fastest.
            let mut fresh: Vec<&Offer> = fresh.collect();
            let costs = self.session.prices().is_some();
            let priced = fresh.iter().map(|offer| match costs {
                true => format!("{}, {}", offer.title, money(offer.price)),
                false => offer.title.clone(),
            });
            let on_sale = priced.collect::<Vec<_>>().join("; ");
            fresh.sort_by(|a, b| b.top_speed.total_cmp(&a.top_speed));
            if let Some((first, others)) = fresh.split_first() {
                let mut one = self.new_engine(first);
                one.on_sale = on_sale;
                let others: Vec<&str> = others.iter().map(|one| one.title.trim()).collect();
                if !others.is_empty() {
                    one.words
                        .push(format!("New as well: {}.", others.join(", ")));
                }
                new.push(one);
            }
        }
        let first = trades
            .keys()
            .filter(|kind| !before.trades.contains_key(*kind));
        for kind in first {
            let one = industries.iter().find(|one| one.kind == *kind);
            let one = one.expect("a kind that stands");
            let near = self.town_near(one.at).unwrap_or_default();
            let mut words = vec![
                // `RT3.lng`, 231.
                format!(
                    "{} stands near {near}, the first of its kind.",
                    one_of(&one.label)
                ),
            ];
            if !is_a_shelf(kind) {
                words.push(format!("{}.", self.does(&one.kind, &one.trade)));
            }
            new.push(Novelty {
                about: About::Industry {
                    works: one.works,
                    at: one.at,
                },
                title: "A new kind of industry".to_string(),
                painting: self.industry_model(&one.kind).map(Painting::Building),
                words,
                figures: Vec::new(),
                slower: 0,
                on_sale: String::new(),
            });
        }
        let changed = trades.iter().filter(|(kind, trade)| {
            let old = before.trades.get(*kind);
            !is_a_shelf(kind)
                && old.is_some_and(|old| (&old.makes, &old.ways) != (&trade.makes, &trade.ways))
        });
        let labelled = |kind: &String| {
            let one = industries.iter().find(|one| one.kind == *kind);
            one_of(one.map_or(kind, |one| &one.label))
        };
        let words: Vec<String> = changed
            .map(|(kind, trade)| format!("{} now {}.", labelled(kind), works(trade)))
            .collect();
        if !words.is_empty() {
            new.push(Novelty {
                about: About::Recipes,
                title: "Industry works in another way".to_string(),
                painting: None,
                words,
                figures: Vec::new(),
                slower: 0,
                on_sale: String::new(),
            });
        }
        // What is gone for a while is not new when it comes again.
        let mut all = before.trades;
        all.extend(trades);
        self.known = Some(Known {
            month,
            year,
            engines,
            trades: all,
            records: self.session.fames().len(),
        });
        // One who runs no company any more has no use for it.
        if matches!(self.session.outcome(), Outcome::Lost { .. }) {
            new.clear();
        }
        new
    }

    /// The records of speed since this was asked last: those are told on their day.
    fn new_records(&mut self) -> Vec<Novelty> {
        let all = self.session.fames().len();
        let Some(known) = self.known.as_mut() else {
            return Vec::new();
        };
        let before = std::mem::replace(&mut known.records, all);
        self.records_since(before)
    }

    fn records_since(&self, before: usize) -> Vec<Novelty> {
        let fames = self.session.fames().iter().skip(before);
        let record = |fame: &engine::session::Fame| {
            let trains = self.session.trains();
            let train = trains.iter().find(|train| train.id == fame.train);
            let engine = train.map(|train| train.consist.locomotive.clone());
            let title = engine.as_deref().map(|name| self.engine_title(name));
            let of = title.map_or(String::new(), |title| format!(", a {}", title.trim()));
            let speed = format!("{:.1}", fame.speed);
            Novelty {
                about: About::Record(fame.train),
                title: "A record of speed".to_string(),
                painting: engine.map(Painting::Engine),
                words: vec![
                    format!(
                        "Train {}{of}, came in with a mean of {speed} miles an hour. No train of \
                         yours was ever as fast.",
                        fame.train
                    ),
                    format!(
                        "People call it the {}. Passengers who board it pay a fifth more from \
                         now on.",
                        fame.name
                    ),
                ],
                figures: Vec::new(),
                slower: 0,
                on_sale: format!("Record of speed: {}, {speed} miles an hour", fame.name),
            }
        };
        fames.map(record).collect()
    }

    fn new_engine(&self, offer: &Offer) -> Novelty {
        let session = &self.session;
        // The best that the company has is the fastest, by what the catalogue says.
        let market = session.market().map(|market| market.models.as_slice());
        let of = |name: &str| market.and_then(|all| all.iter().find(|one| one.name == name));
        let trains = session.trains();
        let owned = trains.iter().filter_map(|one| of(&one.consist.locomotive));
        let best = owned.max_by(|a, b| a.top_speed.total_cmp(&b.top_speed));
        let slower = trains.iter().filter(|one| {
            of(&one.consist.locomotive).is_some_and(|one| one.top_speed < offer.top_speed)
        });
        let mut figures = Vec::new();
        let mut row = |what: &str, new: String, own: Option<String>| {
            figures.push([what.to_string(), new, own.unwrap_or_default()]);
        };
        row(
            "",
            "This one".to_string(),
            best.map(|_| "Your best".to_string()),
        );
        let speed = |speed: f64| format!("{speed:.0}");
        let own = best.map(|one| speed(one.top_speed));
        row("Top speed, miles an hour", speed(offer.top_speed), own);
        if let Some([car, _]) = session.usual_cars() {
            for (cars, percent) in [(4, 0), (4, 2), (8, 2)] {
                let grade = f64::from(percent) / SHOWN_GRADE;
                let reach = |name: &str| {
                    let reach = session.would_reach(name, car * f64::from(cars), grade);
                    reach.map(|reach| format!("{reach:.0}"))
                };
                let what = match percent {
                    0 => format!("With {cars} cars, level"),
                    _ => format!("With {cars} cars, {percent}% uphill"),
                };
                let new = reach(&offer.name).unwrap_or_default();
                row(&what, new, best.and_then(|one| reach(&one.name)));
            }
        }
        if session.prices().is_some() {
            let sale = session.on_sale().unwrap_or_default();
            let sold = best.and_then(|best| sale.iter().find(|one| one.name == best.name));
            let price = best.map(|_| sold.map_or("not sold".to_string(), |one| money(one.price)));
            row("Cost", money(offer.price), price);
            let kept = best.map(|best| money(sold.map_or(best.upkeep, |one| one.upkeep)));
            row("A year, when new", money(offer.upkeep), kept);
        }
        let often = |name: &str| match session.stock()?.engine(name)?.reliability {
            0..=3 => Some("often".to_string()),
            4..=6 => Some("at times".to_string()),
            _ => Some("seldom".to_string()),
        };
        if let Some(new) = often(&offer.name) {
            row("Breaks down", new, best.and_then(|one| often(&one.name)));
        }
        let mut words = Vec::new();
        if let Some(best) = best {
            words.push(format!("Your best is the {}.", best.title.trim()));
        }
        if offer.power == Power::Electric {
            words.push("It is electric, and needs a wire all of its way.".to_string());
        }
        Novelty {
            about: About::Engine(offer.name.clone()),
            title: offer.title.trim().to_string(),
            painting: Some(Painting::Engine(offer.name.clone())),
            words,
            figures,
            slower: slower.count(),
            on_sale: String::new(),
        }
    }
}
