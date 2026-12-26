//! The cargoes, buildings and vehicles of one installation, read once, in the
//! order the original numbers them, with what does not fit together
//! (`docs/evidence/profile-catalogues-v1.md`, #453).
//!
//! Nothing here knows how many records an installation has, or which: a
//! record is found by its name, and a position holds within one catalogue
//! only. [`Catalogue::of`] takes a resolved [`Installation`], so that what is
//! read is the content its identity stands for. Nothing is kept between calls:
//! who reads one twice may keep it, under
//! [`Identity`](crate::profile::Identity), never under a folder.

use std::collections::HashMap;
use std::fmt;
use std::path::Path;

use crate::profile::{Installation, Profile};
use crate::recipes::Industry;
use crate::tiles::ARRAY_LEN;
use crate::typed::{
    scan_family, BuildingType, CarCargo, CarType, CargoType, Locomotive, TypedError,
};
use crate::vehicle::LOCOMOTIVE_KIND;

/// The most cargoes a map has room for: a cell holds 53 numbers of each sort
/// and the original counts cargoes from 1 (`0x0042ae50`).
pub const MOST_CARGOES: usize = ARRAY_LEN - 1;

/// The locomotives that 1.05 counts after all others: it goes over the folder twice and
/// leaves these for the second time (`0x00461f10`).
const COUNTED_LAST: [&str; 8] = [
    "242_a1_l.lco",
    "class_460.lco",
    "class_a1l.lco",
    "class_p8l.lco",
    "class_qjl.lco",
    "gp35l.lco",
    "u1l.lco",
    "zephyrl.lco",
];

/// Records with the names of their files.
pub type Family<T> = Vec<(String, T)>;

/// Every file of one ending in a folder of `Data`, in the original's order:
/// by file name, letters of either case alike (`0x0041ede0`). The first file
/// that does not read is the failure.
fn family<T>(
    root: &Path,
    folder: &str,
    ending: &str,
    parse: fn(&Path, &[u8]) -> Result<T, TypedError>,
) -> Result<Family<T>, TypedError> {
    let scan = scan_family(&root.join("Data").join(folder), ending, parse);
    if let Some(failure) = scan.failures.into_iter().next() {
        return Err(failure);
    }
    let mut records = scan.records;
    records.sort_by_cached_key(|(file, _)| file.to_ascii_lowercase());
    Ok(records)
}

pub fn cargoes(root: &Path) -> Result<Family<CargoType>, TypedError> {
    family(root, "CargoTypes", "cty", CargoType::parse)
}

pub fn industries(root: &Path) -> Result<Family<Industry>, TypedError> {
    family(root, "BuildingTypes", "bca", Industry::parse)
}

pub fn buildings(root: &Path) -> Result<Family<BuildingType>, TypedError> {
    family(root, "BuildingTypes", "bty", BuildingType::parse)
}

pub fn locomotives(root: &Path) -> Result<Family<Locomotive>, TypedError> {
    family(root, "EngineTypes", "lco", Locomotive::parse)
}

/// The typed data of one installation.
#[derive(Debug, Clone, PartialEq)]
pub struct Catalogue {
    pub cargoes: Family<CargoType>,
    /// What buildings make and use up (`.bca`).
    pub industries: Family<Industry>,
    /// What stands on a map (`.bty`); several may follow one behaviour.
    pub buildings: Family<BuildingType>,
    pub locomotives: Family<Locomotive>,
    /// Bodies, tenders and cars (`.car`).
    pub vehicles: Family<CarType>,
    /// What each kind of car is for (`.cgo`).
    pub holds: Family<CarCargo>,
}

impl Catalogue {
    /// The cargo that 1.05 counts with a number, from 1.
    pub fn cargo_numbered(&self, number: usize) -> Option<&CargoType> {
        let (_, cargo) = self.cargoes.get(number.checked_sub(1)?)?;
        Some(cargo)
    }

    /// The locomotive that 1.06 counts with a number, from 1: it goes by the files alone.
    pub fn locomotive_numbered_by_1_06(&self, number: usize) -> Option<&Locomotive> {
        let (_, one) = self.locomotives.get(number.checked_sub(1)?)?;
        Some(one)
    }

    /// The locomotive that 1.05 counts with a number, from 1.
    pub fn locomotive_numbered(&self, number: usize) -> Option<&Locomotive> {
        let last = |file: &str| {
            COUNTED_LAST
                .iter()
                .any(|one| one.eq_ignore_ascii_case(file))
        };
        let of = |late: bool| {
            let all = self.locomotives.iter();
            all.filter(move |(file, _)| last(file) == late)
        };
        let mut all = of(false).chain(of(true));
        all.nth(number.checked_sub(1)?).map(|(_, one)| one)
    }
}

/// Something in a catalogue that does not fit the rest of it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fault {
    /// More cargoes than a map's cells have room for.
    TooManyCargoes { found: usize },
    /// Two records of one name, of which only the first is ever found.
    SameName { name: String, files: [String; 2] },
    /// A recipe names a cargo that is not there.
    NoCargo { file: String, cargo: String },
    /// A building follows a behaviour that is not there.
    NoBehaviour { file: String, behaviour: String },
    /// No car is for the kind a cargo travels in.
    NoCar { file: String, kind: String },
    /// A locomotive's body names a descriptor that is not there.
    NoDescriptor { file: String, descriptor: String },
    /// A locomotive's descriptor that no body names, so nobody can buy it.
    NoBody { file: String },
}

impl Fault {
    /// Whether no world can be made with it, whatever the profile.
    pub fn is_fatal(&self) -> bool {
        matches!(self, Fault::TooManyCargoes { .. })
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fault::TooManyCargoes { found } => write!(
                f,
                "{found} cargoes, and a map has room for {MOST_CARGOES}: remove some from \
                 Data/CargoTypes"
            ),
            Fault::SameName { name, files } => {
                write!(f, "{} and {} are both named {name}", files[0], files[1])
            }
            Fault::NoCargo { file, cargo } => {
                write!(
                    f,
                    "{file}: a recipe names the cargo {cargo}, which no .cty has"
                )
            }
            Fault::NoBehaviour { file, behaviour } => {
                write!(f, "{file}: follows {behaviour}, which no .bca has")
            }
            Fault::NoCar { file, kind } => {
                write!(f, "{file}: travels in a {kind} car, which no .cgo has")
            }
            Fault::NoDescriptor { file, descriptor } => {
                write!(
                    f,
                    "{file}: names the locomotive {descriptor}, which has no .lco"
                )
            }
            Fault::NoBody { file } => write!(f, "{file}: no .car names this locomotive"),
        }
    }
}

/// Why an installation gives no catalogue.
#[derive(Debug)]
pub enum Refused {
    /// A file does not read. Its message has the machine's path; its detail
    /// has not.
    Unreadable(TypedError),
    /// Families without a record, by folder and ending.
    Empty(Vec<&'static str>),
    Broken {
        profile: Profile,
        faults: Vec<Fault>,
    },
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refused::Unreadable(error) => {
                write!(f, "{}: {}", error.file_name(), error.detail())
            }
            Refused::Empty(families) => write!(f, "no records: {}", families.join(", ")),
            Refused::Broken { profile, faults } => {
                write!(
                    f,
                    "{profile}: its data does not fit together, so no world is made"
                )?;
                faults.iter().try_for_each(|fault| write!(f, "; {fault}"))
            }
        }
    }
}

impl std::error::Error for Refused {}

fn same<'a, T>(records: &'a Family<T>, name: impl Fn(&T) -> &str) -> Vec<Fault> {
    let mut first: HashMap<String, &'a str> = HashMap::new();
    let mut faults = Vec::new();
    for (file, record) in records {
        let name = name(record);
        if let Some(other) = first.get(&name.to_ascii_lowercase()) {
            faults.push(Fault::SameName {
                name: name.to_owned(),
                files: [(*other).to_owned(), file.clone()],
            });
        } else {
            first.insert(name.to_ascii_lowercase(), file);
        }
    }
    faults
}

impl Catalogue {
    /// Reads the typed data under an installation's root, unjudged.
    pub fn read(root: &Path) -> Result<Catalogue, Refused> {
        let catalogue = Catalogue {
            cargoes: cargoes(root).map_err(Refused::Unreadable)?,
            industries: industries(root).map_err(Refused::Unreadable)?,
            buildings: buildings(root).map_err(Refused::Unreadable)?,
            locomotives: locomotives(root).map_err(Refused::Unreadable)?,
            vehicles: family(root, "EngineTypes", "car", CarType::parse)
                .map_err(Refused::Unreadable)?,
            holds: family(root, "EngineTypes", "cgo", CarCargo::parse)
                .map_err(Refused::Unreadable)?,
        };
        let empty: Vec<&str> = [
            ("Data/CargoTypes/*.cty", catalogue.cargoes.is_empty()),
            ("Data/BuildingTypes/*.bca", catalogue.industries.is_empty()),
            ("Data/BuildingTypes/*.bty", catalogue.buildings.is_empty()),
            ("Data/EngineTypes/*.lco", catalogue.locomotives.is_empty()),
            ("Data/EngineTypes/*.car", catalogue.vehicles.is_empty()),
            ("Data/EngineTypes/*.cgo", catalogue.holds.is_empty()),
        ]
        .into_iter()
        .filter_map(|(family, empty)| empty.then_some(family))
        .collect();
        if !empty.is_empty() {
            return Err(Refused::Empty(empty));
        }
        Ok(catalogue)
    }

    /// The catalogue of a resolved installation, or why no world can be made
    /// of it. A community profile's data has to fit together. An altered
    /// vanilla installation goes on working, as [`Installation::altered`]
    /// says: its [`Catalogue::faults`] refuse it only where they are fatal.
    pub fn of(installation: &Installation) -> Result<Catalogue, Refused> {
        let profile = installation.profile();
        let catalogue = Catalogue::read(installation.root())?;
        let mut faults = catalogue.faults();
        if profile == Profile::Vanilla105 {
            faults.retain(Fault::is_fatal);
        }
        if !faults.is_empty() {
            return Err(Refused::Broken { profile, faults });
        }
        Ok(catalogue)
    }

    /// Everything in it that does not fit the rest, in the records' order.
    pub fn faults(&self) -> Vec<Fault> {
        let mut faults = Vec::new();
        if self.cargoes.len() > MOST_CARGOES {
            faults.push(Fault::TooManyCargoes {
                found: self.cargoes.len(),
            });
        }
        faults.extend(same(&self.cargoes, |cargo| &cargo.name));
        faults.extend(same(&self.industries, |industry| &industry.name));
        faults.extend(same(&self.locomotives, |engine| &engine.name));
        for (file, industry) in &self.industries {
            for rule in &industry.rules {
                let named = rule.output.iter().chain(&rule.inputs);
                for quantity in named.filter(|one| self.cargo(&one.cargo).is_none()) {
                    faults.push(Fault::NoCargo {
                        file: file.clone(),
                        cargo: quantity.cargo.clone(),
                    });
                }
            }
        }
        for (file, building) in &self.buildings {
            if self.industry(building.behavior()).is_none() {
                faults.push(Fault::NoBehaviour {
                    file: file.clone(),
                    behaviour: building.behavior().to_owned(),
                });
            }
        }
        for (file, cargo) in &self.cargoes {
            if !(self.holds.iter()).any(|(_, car)| car.kind == cargo.car_type) {
                faults.push(Fault::NoCar {
                    file: file.clone(),
                    kind: cargo.car_type.clone(),
                });
            }
        }
        let bodies = || (self.vehicles.iter()).filter(|(_, car)| car.flag == LOCOMOTIVE_KIND);
        for (file, car) in bodies() {
            if !(self.locomotives.iter()).any(|(lco, _)| is_file(lco, &car.lco_name)) {
                faults.push(Fault::NoDescriptor {
                    file: file.clone(),
                    descriptor: car.lco_name.clone(),
                });
            }
        }
        for (file, _) in &self.locomotives {
            if !bodies().any(|(_, car)| is_file(file, &car.lco_name)) {
                faults.push(Fault::NoBody { file: file.clone() });
            }
        }
        faults
    }

    /// A cargo by its name, letters of either case alike.
    pub fn cargo(&self, name: &str) -> Option<&CargoType> {
        let mut records = self.cargoes.iter().map(|(_, cargo)| cargo);
        records.find(|cargo| cargo.name.eq_ignore_ascii_case(name))
    }

    /// A building's behaviour by its name, likewise.
    pub fn industry(&self, name: &str) -> Option<&Industry> {
        let mut records = self.industries.iter().map(|(_, industry)| industry);
        records.find(|industry| industry.name.eq_ignore_ascii_case(name))
    }

    /// A locomotive by the name people see (its body's), with its descriptor.
    pub fn locomotive(&self, title: &str) -> Option<(&CarType, &Locomotive)> {
        let mut bodies = self.vehicles.iter().map(|(_, car)| car);
        let body = bodies.find(|car| {
            car.flag == LOCOMOTIVE_KIND && car.display_name.eq_ignore_ascii_case(title)
        })?;
        let mut engines = self.locomotives.iter();
        let (_, engine) = engines.find(|(file, _)| is_file(file, &body.lco_name))?;
        Some((body, engine))
    }
}

/// Whether a file is that of a name: the name and an ending.
fn is_file(file: &str, name: &str) -> bool {
    file.rsplit_once('.')
        .is_some_and(|(stem, _)| stem.eq_ignore_ascii_case(name))
}
