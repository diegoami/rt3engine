//! What a company can buy by the original's rules: which locomotives are on sale
//! at a date, and what the events of a scenario make of prices
//! (`docs/evidence/locomotives-on-sale-v1.md`, #394). What track costs is in
//! [`crate::pieces`].
//!
//! The rule is `0x0041d550`. A locomotive is sold from June of its first year to
//! the end of its last, where the map allows it: by its name in the map's list,
//! or because the map allows its whole region. An event can put one on sale at any
//! time or take it off, and all of one kind of power likewise. The list the
//! purchase window shows is `0x00511500`'s.

use std::collections::BTreeMap;
use std::fmt::Write;

use rt3_kit::events::kind::Action;
use rt3_kit::events::scenario::Operation;
use rt3_kit::trees::Trees;
use rt3_kit::typed::Power;

use crate::pieces::Factors;
use crate::rules::Change;

/// The version of these rules a new game is started with.
pub const MARKET_VERSION: u32 = 1;

/// No locomotive is sold by an earlier date than this one's.
const FIRST_YEAR: u32 = 1830;
/// The month of its first year in which a locomotive comes on sale.
const FIRST_MONTH: u8 = 6;

/// The one type the original leaves out of what an event does to all of a kind.
const APART: &str = "WhaleL";

/// A type of locomotive, as the installation and the map have it.
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    /// The catalogue name a `BuyTrain` order uses.
    pub name: String,
    /// What the window calls it.
    pub title: String,
    /// The name an event of a scenario uses.
    pub id: String,
    /// The first and the last year it is sold in.
    pub years: [u32; 2],
    pub power: Power,
    /// Miles an hour.
    pub top_speed: f64,
    pub price: f64,
    /// For a year.
    pub upkeep: f64,
    /// The map allows it, by its name or its region.
    pub allowed: bool,
    /// An event for its whole kind reaches it: its region is one the map allows
    /// whole, or the map allows none whole.
    pub in_region: bool,
}

/// The locomotives and trees of a map: a boot input of a session.
#[derive(Debug, Clone, PartialEq)]
pub struct Market {
    /// In the order the original reads its files in, which breaks its ties.
    pub models: Vec<Model>,
    /// The map sells every type at any time.
    pub any_time: bool,
    pub trees: Trees,
}

/// A locomotive as it is offered at a date.
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub name: String,
    pub title: String,
    pub power: Power,
    pub top_speed: f64,
    pub price: f64,
    pub upkeep: f64,
    /// The last year it is sold in.
    pub until: u32,
}

/// Declared: the years a locomotive's price is spread over to weigh it against
/// its upkeep, and the line it is weighed on, in world units.
pub(crate) const YEARS_KEPT: f64 = 20.0;
pub(crate) const USUAL_LINE: f64 = 10_000.0;

/// The ticks a train takes over a line of `length` with a locomotive of a top
/// speed: it gathers and loses speed alike whatever pulls it
/// ([`crate::movement`]), so on a short line none is quicker than another.
fn ticks_over(length: f64, top_speed: f64) -> f64 {
    // Units a tick for a mile an hour, and more of them each tick, in the games
    // that have a market.
    const PER_MILE: f64 = 5.147;
    const GATHERS: f64 = 2.0;
    let fast = (top_speed * PER_MILE).max(1.0);
    if length < fast * fast / GATHERS {
        2.0 * (length / GATHERS).sqrt()
    } else {
        length / fast + fast / GATHERS
    }
}

/// Of what is on sale, what a player who has not chosen is offered (declared):
/// the one that costs least to own for each trip over a usual line, among those
/// `cash` pays for, or the cheapest to buy where it pays for none.
pub fn sensible(offers: &[Offer], cash: f64) -> Option<&Offer> {
    let trip = |offer: &Offer| {
        (offer.price / YEARS_KEPT + offer.upkeep) * ticks_over(USUAL_LINE, offer.top_speed)
    };
    let payable = offers.iter().filter(|offer| offer.price <= cash);
    payable
        .min_by(|a, b| trip(a).total_cmp(&trip(b)))
        .or_else(|| offers.iter().min_by(|a, b| a.price.total_cmp(&b.price)))
}

/// Whom an event changed something for: the original adds up the changes of each
/// and multiplies the sums.
type Owner = u8;

/// What the events of a scenario have made of the market so far.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Effects {
    sums: BTreeMap<(String, Owner), i32>,
}

impl Effects {
    /// The effects of a game that keeps every standing change
    /// ([`crate::effects`]): those of the market among them, for the game, its
    /// company and its player.
    pub(crate) fn of_standing(standing: &crate::effects::Standing) -> Effects {
        let ours = |key: &str| {
            matches!(key, "track-cost" | "graded-track-cost" | "bridge-cost")
                || key.ends_with("engine-cost")
                || key.ends_with("-available")
                || key.starts_with("available ")
                || key.starts_with("cost ")
        };
        let sums = standing.own_sums();
        Effects {
            sums: sums
                .filter(|(key, ..)| ours(key))
                .map(|(key, place, sum)| ((key.to_string(), place.0), sum))
                .collect(),
        }
    }

    /// Takes an event's change if it is one of the market (`0x004315d0`). One that
    /// lasts for a time is not applied: no scenario has one outside a choice.
    pub fn take(&mut self, change: &Change) {
        let name = || {
            let name = change.name.as_deref().unwrap_or_default();
            String::from_utf8_lossy(name).to_ascii_lowercase()
        };
        let (key, sells) = match change.action {
            Action::Modifier(what) => match what {
                "steam-available" | "diesel-available" | "electric-available" => {
                    (what.to_owned(), true)
                }
                "track-cost"
                | "graded-track-cost"
                | "bridge-cost"
                | "engine-cost"
                | "steam-engine-cost"
                | "diesel-engine-cost"
                | "electric-engine-cost" => (what.to_owned(), false),
                _ => return,
            },
            Action::LocomotiveAvailable(_) => (format!("available {}", name()), true),
            Action::LocomotiveCost(_) => (format!("cost {}", name()), false),
            _ => return,
        };
        if change.lasts.is_some() {
            return;
        }
        let subject = &change.subject;
        let owner = match (subject.company, subject.player, subject.territory) {
            (Some(_), _, _) => 1,
            (None, Some(_), _) => 2,
            // Of one territory: no scenario has one, and it is not applied.
            (None, None, Some(_)) => return,
            (None, None, None) => 0,
        };
        // Not to sell is stored as less than nothing.
        let value = if sells && change.value == 0 {
            -1
        } else {
            change.value
        };
        let sum = self.sums.entry((key, owner)).or_insert(0);
        *sum = match change.operation {
            Operation::Add => sum.saturating_add(value),
            _ => value,
        };
    }

    fn of<'a>(&'a self, key: &'a str) -> impl Iterator<Item = i32> + 'a {
        let all = self.sums.iter();
        all.filter(move |((one, _), _)| one == key)
            .map(|(_, sum)| *sum)
    }

    /// Whether something is put on sale (more than 0) or taken off (`0x00436710`).
    fn sold(&self, key: &str) -> i32 {
        self.of(key).fold(0, i32::saturating_add)
    }

    /// What a price is multiplied by (`0x00436590`).
    fn factor(&self, key: &str) -> f64 {
        self.of(key)
            .map(|sum| f64::from(sum.max(-99)) / 100.0 + 1.0)
            .product::<f64>()
            .max(0.01)
    }

    /// The factors of track.
    pub fn of_track(&self) -> Factors {
        Factors {
            overall: self.factor("track-cost"),
            graded: self.factor("graded-track-cost"),
            bridge: self.factor("bridge-cost"),
            ..Factors::default()
        }
    }

    /// The state as text for a digest: nothing until an event changed something.
    pub fn canonical(&self) -> String {
        let mut out = String::new();
        for ((key, owner), sum) in &self.sums {
            writeln!(out, "effect {owner} {} {sum}", key.replace(' ', "_")).unwrap();
        }
        out
    }
}

fn kind(power: Power) -> &'static str {
    match power {
        Power::Steam => "steam",
        Power::Diesel => "diesel",
        Power::Electric => "electric",
    }
}

impl Market {
    /// Whether the original sells a model at a date (`0x0041d550`).
    fn sells(&self, model: &Model, year: u32, month: u8, effects: &Effects) -> bool {
        if self.any_time {
            return true;
        }
        match effects.sold(&format!("available {}", model.id.to_ascii_lowercase())) {
            0 => {}
            // One an event names is sold whatever the year.
            own => return own > 0,
        }
        let all = if model.id.eq_ignore_ascii_case(APART) {
            0
        } else {
            effects.sold(&format!("{}-available", kind(model.power)))
        };
        if all < 0 || !(model.allowed || all > 0 && model.in_region) {
            return false;
        }
        let year = year.max(FIRST_YEAR);
        let [first, last] = model.years;
        (first < year || first == year && month >= FIRST_MONTH) && year <= last
    }

    /// What the original shows where nothing is on sale: the one nearest in years,
    /// not electric (`0x00461cd0`).
    fn nearest(&self, year: u32) -> Option<&Model> {
        let models = self.models.iter();
        models
            .filter(|model| model.power != Power::Electric)
            .min_by_key(|model| {
                let [first, last] = model.years;
                let early = if year < first { 500 } else { 0 };
                let late = if last < year { 50 } else { 0 };
                year.abs_diff(first) + early + late
            })
    }

    fn offer(&self, model: &Model, effects: &Effects) -> Offer {
        let factor = effects.factor("engine-cost")
            * effects.factor(&format!("{}-engine-cost", kind(model.power)))
            * effects.factor(&format!("cost {}", model.id.to_ascii_lowercase()));
        Offer {
            name: model.name.clone(),
            title: model.title.clone(),
            power: model.power,
            top_speed: model.top_speed,
            price: (model.price * factor + 1e-6).trunc(),
            upkeep: model.upkeep,
            until: if self.any_time {
                u32::MAX
            } else {
                model.years[1]
            },
        }
    }

    /// What is for sale at a date, the newest first, as the original lists it.
    /// Electric ones are left out, for a company without electric track.
    pub fn on_sale(&self, year: u32, month: u8, effects: &Effects) -> Vec<Offer> {
        self.on_sale_to(false, (year, month), effects)
    }

    /// The same to a company whose track is `wired` somewhere, or not.
    pub fn on_sale_to(
        &self,
        wired: bool,
        (year, month): (u32, u8),
        effects: &Effects,
    ) -> Vec<Offer> {
        let sold = |model: &&Model| self.sells(model, year, month, effects);
        let mut found: Vec<&Model> = self.running_on(wired).filter(sold).collect();
        if found.is_empty() {
            found.extend(self.nearest(year));
        }
        self.offers(found, effects)
    }

    /// Every one there is, whatever the date and the map, as a sandbox can have it.
    pub fn on_sale_whenever(&self, wired: bool, effects: &Effects) -> Vec<Offer> {
        let mut offers = self.offers(self.running_on(wired).collect(), effects);
        for offer in &mut offers {
            offer.until = u32::MAX;
        }
        offers
    }

    /// Those that run on the track there is.
    fn running_on(&self, wired: bool) -> impl Iterator<Item = &Model> {
        let models = self.models.iter();
        models.filter(move |model| wired || model.power != Power::Electric)
    }

    fn offers(&self, mut found: Vec<&Model>, effects: &Effects) -> Vec<Offer> {
        found.sort_by(|a, b| {
            let title = |model: &Model| model.title.to_ascii_lowercase();
            (b.years[0].cmp(&a.years[0])).then_with(|| title(a).cmp(&title(b)))
        });
        let offers = found.into_iter();
        offers.map(|model| self.offer(model, effects)).collect()
    }

    /// What drives a type, as the events of a scenario name it.
    pub(crate) fn power_of(&self, name: &str) -> Option<&'static str> {
        let named = self.models.iter().find(|model| model.name == name);
        named.map(|model| kind(model.power))
    }

    /// Whether a type is electric: it runs on electric track alone.
    pub fn is_electric(&self, name: &str) -> bool {
        let named = self.models.iter().find(|model| model.name == name);
        named.is_some_and(|model| model.power == Power::Electric)
    }

    /// The boot input as text, for the session's digest.
    pub(crate) fn canonical(&self) -> String {
        let mut out = format!("market {MARKET_VERSION} {}", u8::from(self.any_time));
        let digest = rt3_kit::save::sha256(&self.trees.counts);
        write!(out, " {} ", self.trees.cols).unwrap();
        for byte in digest {
            write!(out, "{byte:02x}").unwrap();
        }
        writeln!(out, " {}", self.models.len()).unwrap();
        for model in &self.models {
            let numbers = [model.top_speed, model.price, model.upkeep].map(f64::to_bits);
            writeln!(
                out,
                "{:?} {:?} {:?} {} {} {} {:x} {:x} {:x} {} {}",
                model.name,
                model.title,
                model.id,
                model.years[0],
                model.years[1],
                kind(model.power),
                numbers[0],
                numbers[1],
                numbers[2],
                u8::from(model.allowed),
                u8::from(model.in_region),
            )
            .unwrap();
        }
        out
    }
}

/// The market of a running game.
#[derive(Debug, Clone)]
pub(crate) struct Dealings {
    pub market: std::sync::Arc<Market>,
    pub effects: Effects,
}
