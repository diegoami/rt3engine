//! What the player calls trains and stations (#693, `docs/evidence/train-priority-v1.md`).
//! The rules go by numbers and by the names that stations get as they are built, which stay:
//! these stand beside them, and only what is shown asks for them.

use std::fmt::Write;

use super::*;

/// The longest name, in characters, as the original's box takes it (`0x004accab`,
/// `0x00506e08`).
pub const LONGEST_NAME: usize = 30;

/// The names given, by number.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Given(BTreeMap<usize, String>);

impl Given {
    /// Takes a name, and none for an empty one.
    pub fn set(&mut self, id: usize, name: String) {
        match name.is_empty() {
            true => self.0.remove(&id),
            false => self.0.insert(id, name),
        };
    }

    pub fn get(&self, id: usize) -> Option<&str> {
        self.0.get(&id).map(String::as_str)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Names {
    pub trains: Given,
    pub stations: Given,
    /// What the player called their company as they founded it, and its emblem.
    pub company: Option<(String, u8)>,
}

impl Names {
    pub fn write(&self, out: &mut String) {
        if let Some((name, emblem)) = &self.company {
            writeln!(out, "named company {emblem} {}", escape(name)).unwrap();
        }
        for (what, given) in [("train", &self.trains), ("station", &self.stations)] {
            for (id, name) in &given.0 {
                writeln!(out, "named {what} {id} {}", escape(name)).unwrap();
            }
        }
    }
}

/// Why a name was refused, in the order the session checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NameRefusal {
    /// The game has one train at a time.
    OneTrain,
    /// The company has no such train.
    UnknownTrain { train: usize },
    /// The company has no such station.
    UnknownStation { station: usize },
    /// It has more characters than so many.
    TooLong { most: usize },
    /// It has a character that cannot be written.
    Unwritable,
    /// A number alone would be taken for another train's.
    Number,
}

impl NameRefusal {
    /// The reason's name, as the message area shows it.
    pub fn name(&self) -> &'static str {
        match self {
            NameRefusal::OneTrain => "OneTrain",
            NameRefusal::UnknownTrain { .. } => "UnknownTrain",
            NameRefusal::UnknownStation { .. } => "UnknownStation",
            NameRefusal::TooLong { .. } => "NameTooLong",
            NameRefusal::Unwritable => "NameUnwritable",
            NameRefusal::Number => "NameIsNumber",
        }
    }
}

pub(super) fn check_name(name: &str) -> Result<String, NameRefusal> {
    let name = name.trim();
    if name.chars().count() > LONGEST_NAME {
        return Err(NameRefusal::TooLong { most: LONGEST_NAME });
    }
    if name.chars().any(char::is_control) {
        return Err(NameRefusal::Unwritable);
    }
    Ok(name.to_string())
}

impl Session {
    /// Checks a `NameTrain` as [`Session::apply`] would, without applying it: the name as it
    /// is kept. The original takes a number for a place in the list and moves the train there
    /// (`0x004ab730`), which this game does not.
    pub fn check_train_name(&self, train: usize, name: &str) -> Result<String, NameRefusal> {
        self.has_train(train).map_err(|why| match why {
            // No map bars names.
            RetireRefusal::OneTrain | RetireRefusal::Barred => NameRefusal::OneTrain,
            RetireRefusal::UnknownTrain { train } => NameRefusal::UnknownTrain { train },
        })?;
        let name = check_name(name)?;
        if !name.is_empty() && name.chars().all(|one| one.is_ascii_digit()) {
            return Err(NameRefusal::Number);
        }
        Ok(name)
    }

    /// The same of a `NameStation`.
    pub fn check_station_name(&self, station: usize, name: &str) -> Result<String, NameRefusal> {
        if !self.stations.iter().any(|one| one.id == station) {
            return Err(NameRefusal::UnknownStation { station });
        }
        check_name(name)
    }

    /// The name the player gave a train, or the one that its record gave it.
    pub fn train_name(&self, train: usize) -> Option<&str> {
        let given = self.names.trains.get(train);
        given.or_else(|| self.fleet.as_ref()?.fame(train))
    }

    /// The name the player gave their company as they founded it.
    pub fn company_name(&self) -> Option<&str> {
        let (name, _) = self.names.company.as_ref()?;
        (!name.is_empty()).then_some(name.as_str())
    }

    /// The emblem they chose for it, from 0.
    pub fn emblem(&self) -> Option<u8> {
        self.names.company.as_ref().map(|(_, emblem)| *emblem)
    }

    /// The name the player gave a station.
    pub fn station_name(&self, station: usize) -> Option<&str> {
        self.names.stations.get(station)
    }

    /// What a station is called that the rules know by its label: the name the player gave
    /// it, or the label.
    pub fn called<'a>(&'a self, label: &'a str) -> &'a str {
        if self.names.stations.0.is_empty() {
            return label;
        }
        let station = self.stations.iter().find(|one| one.label == label);
        let name = station.and_then(|one| self.station_name(one.id));
        name.unwrap_or(label)
    }
}
