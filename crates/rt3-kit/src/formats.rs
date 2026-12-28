//! Which versions of the original's files are read, by which rules and how far
//! (`docs/evidence/save-formats-v1.md`, #454), and whether what a save names
//! is in an installation's catalogue.
//!
//! The first word of a map or a save is the version of its **format**. It says
//! nothing of the rules a game was played by: that is the profile's
//! (`docs/compatibility-profiles.md`, *Four things kept apart*), so whoever
//! opens a file gives both.

use std::collections::BTreeSet;
use std::fmt;

use crate::catalogue::Catalogue;
use crate::events::kind::{Action, Measure};
use crate::events::scenario::{
    Comparison, Display, Join, Mode, Operand, Operation, Scenario, Target, Tested, Trigger,
};
use crate::profile::Rules;
use crate::save::SaveGame;
use crate::trade::TRADE_SLOTS;

/// What 1.05 writes, and what every map of version 1.05 is.
pub const V9701: u32 = 9701;
/// What 1.05 writes in place of 9701 where a train has one of eight
/// locomotives. One function writes both, and lays them out alike.
pub const V9801: u32 = 9801;
/// What the program wrote before 1.05, and three of the maps are that the game came with. The
/// original asks for a version at eight places as it reads one, and for none above 9608
/// (`0x00443e3c`), so these are laid out as 9701, but for the tag of their terrain.
pub const V9609: u32 = 9609;
pub const V9610: u32 = 9610;
/// What the community patch writes, always.
pub const V9901: u32 = 9901;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum File {
    Map,
    Save,
}

/// How far a file is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reading {
    /// A world can be made of it.
    World,
    /// A session can begin from the state it has, and no trip is made of it.
    State,
    /// Its sections and names can be listed, and no world is made of it.
    Inventory,
    Refused(Why),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// The original program of these rules does not open it either.
    OriginalRefuses,
    /// The original opens it, and nobody has checked one here.
    Unchecked,
    /// The version is none of those known.
    Unknown,
}

impl fmt::Display for Why {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Why::OriginalRefuses => "the original of these rules does not open it either",
            Why::Unchecked => "no file of this version has been checked",
            Why::Unknown => "this version is not known",
        })
    }
}

/// How far a run of these rules reads a file of this version.
pub fn reading(rules: Rules, file: File, version: u32) -> Reading {
    match (version, file, rules) {
        (V9701, _, _) => Reading::World,
        (V9901, _, Rules::V105) => Reading::Refused(Why::OriginalRefuses),
        // Of a map without anything that is new in 1.06 ([`new_in_1_06`]).
        (V9901, File::Map, Rules::Community106) => Reading::World,
        // Each by the program that writes it. That 1.06 opens a 9801 one is read in its
        // code, and was not seen.
        (V9801, File::Save, Rules::V105) | (V9901, File::Save, Rules::Community106) => {
            Reading::State
        }
        (V9801, File::Save, _) => Reading::Inventory,
        (V9609 | V9610, File::Map, _) => Reading::World,
        (V9801 | V9609 | V9610, _, _) => Reading::Refused(Why::Unchecked),
        _ => Reading::Refused(Why::Unknown),
    }
}

/// Every reader of a file's *meaning* asks this first: `None` for a version
/// whose sections may parse and whose numbers may say something else. A file of the
/// community patch says the same as one of 1.05 where it has nothing that is
/// [new in 1.06](new_in_1_06). What only lists sections and names does not ask.
///
/// Older versions pass, as they always have; their callers look at them.
pub(crate) fn meaning(bytes: &[u8]) -> Option<()> {
    match crate::map::GmpMap::peek_version(bytes)? {
        // Laid out as 9701 by the one function that writes both.
        V9801 => Some(()),
        V9901 => new_in_1_06(bytes).is_none().then_some(()),
        _ => Some(()),
    }
}

/// Where the scenario object has the lock of the economy, and beside it what 1.06 has of
/// weather and speed (`0x00434af0`, `0x00435603`). 1.05 has no use for the four bytes, and
/// 1.06 clears them of an older file.
const LOCKS_AT: usize = 0x39;
/// The kinds of effect of the locomotives past the hundredth, which 1.05 has not. Those before
/// have other numbers in 1.06, and are read
/// ([`Action::of_a_locomotive_in_1_06`](crate::events::kind::Action::of_a_locomotive_in_1_06)).
const PAST_THE_HUNDREDTH: std::ops::RangeInclusive<i32> = 0x1c9..=0x1f6;

/// What of a file of version 9901 has a meaning that 1.05 does not give it, by
/// `docs/evidence/rules-106-v1.md`, *Driven by data*: the first such thing found. A file
/// without any was compared with its 9701 twin, and says the same in every field that is
/// read here. No file that has one is at hand, so none is played.
pub fn new_in_1_06(bytes: &[u8]) -> Option<&'static str> {
    let locks = crate::map::SCENARIO_FRAME_AT + LOCKS_AT;
    match bytes.get(locks..locks + 4) {
        Some([0, 0, 0, 0]) => {}
        Some(_) => return Some("a locked economy, a weather or a speed of its own"),
        None => return Some("a scenario that cannot be read"),
    }
    let Some(trade) = crate::trade::read_any(bytes) else {
        return Some("a trade that cannot be read");
    };
    let mut recipes = trade.trades.iter().flat_map(|one| &one.rules);
    if recipes.any(|one| one.upgraded_only || one.before_upgrade_only || one.hidden) {
        return Some("a recipe for before or after an upgrade");
    }
    match crate::events::scenario::read_any(bytes) {
        Some(scenario) => new_in_events(&scenario),
        None => Some("events that cannot be read"),
    }
}

fn new_in_events(scenario: &Scenario) -> Option<&'static str> {
    for event in &scenario.events {
        let lists = event.effects.iter();
        let strange = matches!(event.trigger, Trigger::Unknown(_))
            || matches!(event.display, Display::Unknown(_))
            || matches!(event.mode, Mode::Unknown(_))
            || [event.companies, event.players]
                .iter()
                .any(|one| matches!(one, Tested::Unknown(_)))
            || lists
                .clone()
                .any(|list| matches!(list.target, Target::Unknown(_)))
            || (event.conditions.iter()).any(|one| matches!(one.join, Join::Unknown(_)));
        if strange {
            return Some("an event of a kind that 1.05 has not");
        }
        for one in &event.conditions {
            if one.kind == 0 || matches!(one.measure, Measure::Unknown(_)) {
                return Some("an event with a condition of 1.06");
            }
            if matches!(one.comparison, Comparison::Unknown(_)) {
                return Some("an event with a comparison of 1.06");
            }
            // No file at hand compares with one, so how it is numbered was not seen.
            if matches!(
                one.operand,
                Operand::Current(Action::LocomotiveAvailable(_) | Action::LocomotiveCost(_))
            ) {
                return Some("an event that asks for what is changed of a locomotive");
            }
        }
        for one in lists.flat_map(|list| &list.effects) {
            if PAST_THE_HUNDREDTH.contains(&one.kind) {
                return Some("an event about a locomotive past the hundredth");
            }
            if matches!(one.action, Action::Unknown(_)) {
                return Some("an event with an effect of 1.06");
            }
            if matches!(one.operation, Operation::Unknown(_)) {
                return Some("an event that reckons as 1.05 cannot");
            }
            if one.action == Action::CompanyTrackPiecesBuildable && one.value < 0 {
                return Some("an event that takes track away from what may be laid");
            }
        }
    }
    None
}

/// Something a save names that a catalogue has not.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Unknown {
    /// A cell holds a price, a demand or a stock of a cargo past the last. The
    /// original counts them from 1.
    Cargo { number: usize },
    /// A building stands whose type is not there.
    Building { name: String },
    /// The scenario's list has a behaviour that is not there.
    Behaviour { name: String },
    /// A locomotive, a tender or a car of a train.
    Vehicle { id: String },
    /// A vehicle, a building or the scenario's list does not read.
    Unreadable { what: &'static str },
}

impl fmt::Display for Unknown {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Unknown::Cargo { number } => write!(f, "cargo number {number}"),
            Unknown::Building { name } => write!(f, "building {name}"),
            Unknown::Behaviour { name } => write!(f, "listed building type {name}"),
            Unknown::Vehicle { id } => write!(f, "vehicle {id}"),
            Unknown::Unreadable { what } => write!(f, "unreadable {what}"),
        }
    }
}

fn text(field: &[u8]) -> String {
    let used = field.iter().take_while(|byte| **byte != 0);
    used.map(|byte| char::from(*byte)).collect()
}

/// `Port03` or `Warehouse03`: a family and one of its twelve slots.
fn slot(name: &str) -> Option<&str> {
    let (family, number) = name.split_at_checked(name.len().checked_sub(2)?)?;
    let known = ["port", "warehouse"].contains(&family.to_ascii_lowercase().as_str());
    let number: usize = number.parse().ok()?;
    (known && number < TRADE_SLOTS).then_some(family)
}

/// What a save names that the catalogue has not, each once and in order. A
/// save of another installation's content shows here; an empty answer is no
/// proof that the content is the same.
///
/// The map's list of locomotives is left out: shipped ones have names of
/// earlier catalogues, which fit nothing (`crate::locomotives`).
pub fn unknown_to(catalogue: &Catalogue, save: &SaveGame, bytes: &[u8]) -> Vec<Unknown> {
    let mut found = BTreeSet::new();
    let behaviour = |name: &str| {
        let family = slot(name).unwrap_or(name);
        catalogue
            .industry(name)
            .or_else(|| catalogue.industry(family))
    };
    for cell in &save.tiles.records {
        for number in catalogue.cargoes.len() + 1..cell.first_u16.len() {
            let held = cell.first_u16[number] != 0
                || cell.second_u16[number] != 0
                || cell.values_f32[number] != 0.0;
            if held {
                found.insert(Unknown::Cargo { number });
            }
        }
    }
    for record in &save.buildings.records {
        let Some(label) = record.label_bytes().map(text) else {
            found.insert(Unknown::Unreadable { what: "building" });
            continue;
        };
        let mut types = catalogue.buildings.iter();
        let own = types.any(|(_, one)| one.names[0].eq_ignore_ascii_case(&label));
        if !own && !slot(&label).is_some_and(|_| behaviour(&label).is_some()) {
            found.insert(Unknown::Building { name: label });
        }
    }
    match crate::trade::listed(bytes) {
        Some(listed) => {
            let names = listed.into_iter().map(|(name, _)| name);
            let unknown = names.filter(|name| behaviour(name).is_none());
            found.extend(unknown.map(|name| Unknown::Behaviour { name }));
        }
        None => {
            found.insert(Unknown::Unreadable {
                what: "list of building types",
            });
        }
    }
    for car in &save.cars.records {
        let Some(id) = crate::rail::vehicle_id(car).map(text) else {
            found.insert(Unknown::Unreadable { what: "vehicle" });
            continue;
        };
        let mut types = catalogue.vehicles.iter();
        if !types.any(|(_, one)| one.id_name.eq_ignore_ascii_case(&id)) {
            found.insert(Unknown::Vehicle { id });
        }
    }
    found.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_direction_is_told_apart() {
        use Reading::{Inventory, Refused, State, World};
        const OLD: Rules = Rules::V105;
        const NEW: Rules = Rules::Community106;
        for (rules, version, map, save) in [
            (OLD, 9701, World, World),
            (NEW, 9701, World, World),
            (OLD, 9801, Refused(Why::Unchecked), State),
            (NEW, 9801, Refused(Why::Unchecked), Inventory),
            (
                OLD,
                9901,
                Refused(Why::OriginalRefuses),
                Refused(Why::OriginalRefuses),
            ),
            (NEW, 9901, World, State),
            (OLD, 9610, World, Refused(Why::Unchecked)),
            (NEW, 9902, Refused(Why::Unknown), Refused(Why::Unknown)),
            (OLD, 0, Refused(Why::Unknown), Refused(Why::Unknown)),
        ] {
            let found = [File::Map, File::Save].map(|file| reading(rules, file, version));
            assert_eq!(found, [map, save], "{} {version}", rules.id());
        }
    }

    /// Each thing of an event that 1.06 alone gives a meaning to, one at a time.
    #[test]
    fn an_event_of_1_06_is_told_from_one_that_1_05_could_have() {
        use crate::events::scenario::*;
        let list = |effects| EffectList {
            target: Target::Game,
            territory: 0,
            once_per_object: false,
            effects,
        };
        let told = |condition: &dyn Fn(&mut Condition), effect: &dyn Fn(&mut Effect)| {
            let mut one = Condition {
                kind: 46,
                measure: Measure::Always,
                comparison: Comparison::Equal,
                operand: Operand::Value(0),
                join: Join::And,
                places: [0; 2],
                cargo: None,
            };
            condition(&mut one);
            let mut does = Effect {
                kind: 2,
                action: Action::CompanyCash,
                value: 5,
                operation: Operation::Add,
                lasts: None,
                site: None,
                name: None,
            };
            effect(&mut does);
            let event = ScenarioEvent {
                id: 1,
                name: Vec::new(),
                text: Vec::new(),
                headline: Vec::new(),
                answers: Default::default(),
                display: Display::Newspaper,
                trigger: Trigger::MonthEnd,
                mode: Mode::Both,
                once: true,
                companies: Tested::All,
                players: Tested::All,
                territory: Territory::None,
                conditions: vec![one],
                // The last of its four lists counts as the first does.
                effects: [list(vec![]), list(vec![]), list(vec![]), list(vec![does])],
            };
            new_in_events(&Scenario {
                events: vec![event],
                end_offset: 0,
            })
        };
        let (keep, stay) = (|_: &mut Condition| {}, |_: &mut Effect| {});
        assert_eq!(told(&keep, &stay), None);
        assert_eq!(told(&keep, &|one| one.kind = 0xf0), None);
        assert_eq!(told(&keep, &|one| one.kind = 0x1f7), None);
        for kind in [0xf1, 0xfb, 0x160, 0x1c4] {
            assert_eq!(told(&keep, &|one| one.kind = kind), None, "{kind}");
        }
        for kind in [0x1c9, 0x1f6] {
            assert!(told(&keep, &|one| one.kind = kind).is_some(), "{kind}");
        }
        assert!(told(&keep, &|one| one.operation = Operation::Unknown(3)).is_some());
        assert!(told(&keep, &|one| one.action = Action::Unknown(900)).is_some());
        let pieces = |value| {
            move |one: &mut Effect| {
                (one.action, one.value) = (Action::CompanyTrackPiecesBuildable, value);
            }
        };
        assert!(told(&keep, &pieces(-1)).is_some() && told(&keep, &pieces(1)).is_none());
        assert!(told(&|one| one.kind = 0, &stay).is_some());
        assert!(told(&|one| one.comparison = Comparison::Unknown(9), &stay).is_some());
        assert!(told(&|one| one.measure = Measure::Unknown(900), &stay).is_some());
    }

    #[test]
    fn a_slot_has_a_family_and_one_of_twelve_numbers() {
        assert_eq!(slot("Port03"), Some("Port"));
        assert_eq!(slot("warehouse11"), Some("warehouse"));
        for name in ["Port12", "Port", "House01", "Portxx", "3", ""] {
            assert_eq!(slot(name), None, "{name}");
        }
    }
}
