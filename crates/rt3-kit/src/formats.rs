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
use crate::profile::Rules;
use crate::save::SaveGame;
use crate::trade::TRADE_SLOTS;

/// What 1.05 writes, and what every map of version 1.05 is.
pub const V9701: u32 = 9701;
/// What 1.05 writes in place of 9701 where a train has one of eight
/// locomotives. No such file is at hand.
pub const V9801: u32 = 9801;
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
        (V9901, File::Save, Rules::Community106) => Reading::Inventory,
        // The three oldest maps the game came with.
        (9609 | 9610, File::Map, _) => Reading::Inventory,
        (V9901 | V9801 | 9609 | 9610, _, _) => Reading::Refused(Why::Unchecked),
        _ => Reading::Refused(Why::Unknown),
    }
}

/// Every reader of a file's *meaning* asks this first: `None` for a version
/// whose sections may parse and whose numbers may say something else. The
/// community patch counts its events' effects in another way, and gives words
/// of the scenario a use that 1.05 has not. What only lists sections and names
/// does not ask.
///
/// Older versions pass, as they always have; their callers look at them.
pub(crate) fn meaning(bytes: &[u8]) -> Option<()> {
    let version = crate::map::GmpMap::peek_version(bytes)?;
    (!matches!(version, V9801 | V9901)).then_some(())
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
        use Reading::{Inventory, Refused, World};
        const OLD: Rules = Rules::V105;
        const NEW: Rules = Rules::Community106;
        for (rules, version, map, save) in [
            (OLD, 9701, World, World),
            (NEW, 9701, World, World),
            (OLD, 9801, Refused(Why::Unchecked), Refused(Why::Unchecked)),
            (NEW, 9801, Refused(Why::Unchecked), Refused(Why::Unchecked)),
            (
                OLD,
                9901,
                Refused(Why::OriginalRefuses),
                Refused(Why::OriginalRefuses),
            ),
            (NEW, 9901, Refused(Why::Unchecked), Inventory),
            (OLD, 9610, Inventory, Refused(Why::Unchecked)),
            (NEW, 9902, Refused(Why::Unknown), Refused(Why::Unknown)),
            (OLD, 0, Refused(Why::Unknown), Refused(Why::Unknown)),
        ] {
            let found = [File::Map, File::Save].map(|file| reading(rules, file, version));
            assert_eq!(found, [map, save], "{} {version}", rules.id());
        }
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
