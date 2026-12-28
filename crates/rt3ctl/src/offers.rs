//! What is offered for a line between two towns: a map promises a right or money to who joins
//! them, and tells the player so in a text (*California Island*: "Connect the city of Santa Rosa
//! to Winnefred and they will give you immediate access rights to the rest of California").
//!
//! An offer counts from the day on which both towns have stood in one text that was shown. What
//! it gives is taken from the event that gives it, as the goals are read from theirs.
//!
//! Cities offer money too, to who joins them to any other first (`docs/evidence/city-bonus-v1.md`):
//! the sum stands behind the city's name on the map.

use std::collections::BTreeMap;

use engine::session::{Session, Voice};
use rt3_kit::events::kind::{Action, Measure};
use rt3_kit::events::scenario::{Display, Operand, Operation, ScenarioEvent, Territory};
use rt3_kit::typed::plain_name;

/// What somebody gives to who joins two towns by track.
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub towns: [String; 2],
    /// Dollars for the company.
    pub cash: f64,
    /// The territories whose rights it gives.
    pub rights: Vec<i32>,
}

/// What cities offer now to the first railroad that connects them, by their names.
pub fn of_cities(session: &Session) -> BTreeMap<String, f64> {
    let places = session.places();
    let offers = session.city_offers();
    offers
        .filter_map(|(city, sum)| Some((places.get(city)?.name.clone(), sum as f64)))
        .collect()
}

/// The offers the player knows of whose towns are not joined yet.
pub fn offers(session: &Session) -> Vec<Offer> {
    let Some(rules) = session.scenario_rules() else {
        return Vec::new();
    };
    let texts = shown(session);
    let events = rules.rules.events().iter();
    events
        .filter_map(|event| {
            let towns = towns_of(event)?.map(|id| rules.cities.get(&id).cloned());
            let [Some(a), Some(b)] = towns else {
                return None;
            };
            let told = |text: &String| text.contains(&a) && text.contains(&b);
            if !texts.iter().any(told) || session.cities_joined(&a, &b) || session.is_shut(event) {
                return None;
            }
            gift(event, [a, b])
        })
        .collect()
}

/// The texts of the map that were shown so far.
fn shown(session: &Session) -> Vec<String> {
    let events = session.news().iter().filter_map(|said| match said.voice {
        Voice::Event(id) => session.event(id),
        _ => None,
    });
    let words = |text: &Vec<u8>| String::from_utf8_lossy(text).into_owned();
    let texts = events.flat_map(|event| [words(&event.text), words(&event.headline)]);
    texts.collect()
}

/// The two towns an event asks to be joined, where it asks nothing else and does what it does
/// but once.
fn towns_of(event: &ScenarioEvent) -> Option<[i32; 2]> {
    let mut asked = None;
    for condition in &event.conditions {
        match condition.measure {
            // The evaluator's own: they say whom the event is about.
            Measure::ForceCompanies | Measure::ForcePlayers | Measure::ForceTerritories => {}
            Measure::CityToCity { .. }
                if asked.is_none() && condition.operand == Operand::Value(1) =>
            {
                asked = Some(condition.places);
            }
            _ => return None,
        }
    }
    asked.filter(|_| event.once && event.display != Display::Choice)
}

/// What the event gives, or `None` where that is nothing, or something is taken too.
fn gift(event: &ScenarioEvent, towns: [String; 2]) -> Option<Offer> {
    let mut offer = Offer {
        towns: towns.map(|town| plain_name(&town).to_string()),
        cash: 0.0,
        rights: Vec::new(),
    };
    for effect in &event.effects[0].effects {
        match (effect.action, effect.operation) {
            (Action::CompanyCash, Operation::Add) => offer.cash += f64::from(effect.value),
            (Action::TerritoryAccess, _) if effect.value != 0 => {
                if let Territory::One(id) = event.territory {
                    offer.rights.push(id as i32);
                }
            }
            _ => {}
        }
    }
    let gives = offer.cash > 0.0 || !offer.rights.is_empty();
    (gives && offer.cash >= 0.0).then_some(offer)
}
