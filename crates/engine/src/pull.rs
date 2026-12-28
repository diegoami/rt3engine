//! How a train is pulled (#413, `docs/evidence/train-movement-v1.md`): what a
//! locomotive makes of its cars' weight, of slopes, bends and bridges, how it gathers
//! speed, what it takes along of water, sand and oil, and when it breaks down.
//!
//! The rules are the original's (`0x004b0310`, `0x004aaee0`, `0x004a7c10`,
//! `0x004afa10`). It has pieces of track with a heading and a slope of their own; a way
//! here is a line, so [`Slopes`] cuts it into pieces of the same length. Powers and
//! angles are worked out with square roots alone, so that every machine comes to the
//! same speed.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path as FsPath;
use std::sync::OnceLock;

use rt3_kit::catalogue::{Catalogue, Family};
use rt3_kit::typed::{scan_family, CarCargo, CarType, CargoType, Locomotive, Power};

use crate::bridge::PIECE;
use crate::carriage::Extras;
use crate::services::{Serves, Supply};
use crate::world::WorldError;

/// The version of these rules a new game is started with.
pub const PULL_VERSION: u32 = 1;

/// World units a minute for each mile an hour: a piece of the original's terrain grid
/// is 92, and it moves by speed / 400 of one in an hour.
pub const UNITS_PER_MPH_MINUTE: f64 = 92.0 / 24_000.0;
/// Minutes of the original's month.
pub const MINUTES_A_MONTH: f64 = 40_320.0;
const DAY: f64 = 1_440.0;

/// Days from rest to what a train can reach, by the locomotive's class (`0x005f345c`).
const DAYS: [f64; 10] = [57.0, 52.0, 47.0, 42.0, 37.0, 32.0, 27.0, 22.0, 17.0, 12.0];
/// How often a train breaks down, by the locomotive's reliability (`0x005f3430`).
const RELIABILITY: [f64; 11] = [
    4.5, 3.0, 2.05714, 1.63636, 1.28571, 1.0, 0.72, 0.45, 0.3, 0.15, 0.075,
];
/// The part of its angle a slope counts with (`0x0041ab80`).
const SLOPE: f64 = 0.18;
const QUARTER_TURN: f64 = std::f64::consts::FRAC_PI_2;
/// What a piece of track takes of a full tank of water and of the oil, and a slope of
/// one radian of the sand (`0x004afa10`).
const WATER: f64 = 0.0022;
const OIL: f64 = 0.000_82;
const SAND: f64 = 0.011 * 1.12;
/// Minutes to fill up with water and sand, and with oil (`0x004b10d0`).
const FILL_WATER: f64 = 14_400.0;
const FILL_OIL: f64 = 18_720.0;
/// What the computer's trains use of what they have less than half of (`0x004afa10`), and
/// how much quicker they gather speed (`0x004b0310`).
const EASED: f64 = 0.4;
pub const QUICKER: f64 = 1.3;
/// A train looks for a tower or a shed below so much.
pub const LOW: f64 = 0.6;
/// Minutes it stands at one before and after it is filled up.
const HALT: f64 = 4_320.0;
/// Minutes a train halts at a shed before it is filled up; it goes on at once then.
const SHED_HALT: f64 = 7_200.0;
/// How long a train that breaks down runs out, and how long it then stands.
pub const RUNS_OUT: f64 = 18_720.0;
pub const REPAIRED_IN: f64 = 23_040.0;
/// It is looked at for a breakdown each so many pieces.
const LOOKED_AT: u32 = 40;
/// A train slows for its stop over the last three pieces (`0x004aa590`): it sees the stop when
/// that is four pieces on, and brakes from the middle of its next piece (#567,
/// `docs/evidence/one-way-timed-v1.md`).
pub const BRAKES_OVER: f64 = 3.0 * PIECE;
/// The same in games of before: as far as the original looks for the stop.
pub const BRAKED_OVER: f64 = 5.0 * PIECE;

/// A type of locomotive as the rules need it.
#[derive(Debug, Clone, PartialEq)]
pub struct Engine {
    /// The catalogue name a `BuyTrain` order uses.
    pub name: String,
    /// The original's own name of it, as its saves have it.
    pub id: String,
    pub power: Power,
    /// Miles an hour.
    pub top_speed: f64,
    /// Tons, with its tender.
    pub weight: f64,
    /// The tons of cars it pulls on level track without losing speed.
    pub free: f64,
    /// So many tons more take a fiftieth of its speed.
    pub fiftieth: f64,
    /// Its class of acceleration and of reliability.
    pub gathers: u32,
    pub reliability: u32,
    /// Dollars for a thousand tons over about 16 miles.
    pub fuel: f64,
}

/// A kind of car, of the years it is loaded in.
#[derive(Debug, Clone, PartialEq)]
pub struct Car {
    /// Upper case, as the cargoes name it.
    pub kind: String,
    pub years: [u32; 2],
    /// Tons. It is the same whatever the car holds.
    pub weight: f64,
}

/// The locomotives and cars of an installation: a boot input of a session.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stock {
    pub engines: Vec<Engine>,
    pub cars: Vec<Car>,
    /// What a caboose, a dining car and a seeder weigh. No part of the text in the digest, which is
    /// older than they are.
    pub extras: [Vec<Car>; 3],
    /// The kind of car each cargo travels in.
    pub cargo: BTreeMap<String, String>,
}

/// What a car weighs that no file tells of, and the kinds a train's speed is told for.
const USUAL_CAR: f64 = 10.0;
const FREIGHT_CAR: &str = "BOX";
const EXPRESS_CAR: &str = "PASSENGER";
const TENDER: u32 = 3;
const CARGO_CAR: u32 = 1;
/// Caboose, dining car and seeder.
const EXTRA_CARS: [u32; 3] = [0, 4, 5];

fn of_the_year(cars: &[Car], year: u32) -> f64 {
    let mut cars = cars.iter();
    let car = cars.find(|car| (car.years[0]..=car.years[1]).contains(&year));
    car.map_or(USUAL_CAR, |car| car.weight)
}

impl Stock {
    /// Reads them from the installation at `home`.
    pub fn read(home: &FsPath) -> Result<Stock, WorldError> {
        fn all<T>(
            dir: &FsPath,
            ending: &str,
            parse: fn(&FsPath, &[u8]) -> Result<T, rt3_kit::typed::TypedError>,
        ) -> Result<Vec<(String, T)>, WorldError> {
            let scan = scan_family(dir, ending, parse);
            match scan.failures.into_iter().next() {
                Some(failure) => Err(WorldError::new(dir, failure.detail().to_owned())),
                None => Ok(scan.records),
            }
        }
        let dir = home.join("Data/EngineTypes");
        let engines = all(&dir, "lco", Locomotive::parse)?;
        let bodies = all(&dir, "car", CarType::parse)?;
        let holds = all(&dir, "cgo", CarCargo::parse)?;
        let cargo = all(&home.join("Data/CargoTypes"), "cty", CargoType::parse)?;
        Ok(Stock::of(&engines, &bodies, &holds, &cargo))
    }

    /// [`Stock::read`] from a catalogue that was read. The records are taken in
    /// the order a folder is scanned in, by the bytes of their names: a
    /// session's digest has them in it.
    pub fn read_with(catalogue: &Catalogue) -> Stock {
        fn scanned<T: Clone>(family: &Family<T>) -> Family<T> {
            let mut records = family.clone();
            records.sort_by(|(a, _), (b, _)| a.cmp(b));
            records
        }
        Stock::of(
            &scanned(&catalogue.locomotives),
            &scanned(&catalogue.vehicles),
            &scanned(&catalogue.holds),
            &scanned(&catalogue.cargoes),
        )
    }

    fn of(
        engines: &Family<Locomotive>,
        bodies: &Family<CarType>,
        holds: &Family<CarCargo>,
        cargo: &Family<CargoType>,
    ) -> Stock {
        let stem = |file: &str| file[..file.len() - 4].to_ascii_lowercase();
        let weight_of = |engine: &Locomotive| {
            // Its own body has its name, and its tender that with a T for the last
            // letter (`0x00461f10`).
            let name = engine.name.to_ascii_lowercase();
            let body = bodies.iter().map(|(_, car)| car);
            let own = body
                .clone()
                .find(|car| car.flag != TENDER && car.id_name.eq_ignore_ascii_case(&engine.name));
            let mut tenders = body.filter(|car| car.flag == TENDER);
            let tender = tenders.find(|car| {
                let id = car.id_name.to_ascii_lowercase();
                id.len() > 1 && name.starts_with(&id[..id.len() - 1])
            });
            [own, tender]
                .into_iter()
                .flatten()
                .map(|car| f64::from(car.weight()))
                .sum()
        };
        let engines = engines.iter().filter_map(|(file, engine)| {
            Some(Engine {
                name: file[..file.len() - 4].to_string(),
                id: engine.name.clone(),
                power: engine.power()?,
                top_speed: f64::from(engine.top_speed()),
                weight: weight_of(engine),
                free: f64::from(engine.free_weight()),
                fiftieth: f64::from(engine.weight_a_fiftieth()),
                gathers: engine.acceleration(),
                reliability: engine.reliability(),
                fuel: f64::from(engine.fuel()).trunc(),
            })
        });
        let cars = bodies.iter().filter(|(_, car)| car.flag == CARGO_CAR);
        let cars = cars.filter_map(|(file, car)| {
            let (_, holds) = holds.iter().find(|(name, _)| stem(name) == stem(file))?;
            Some(Car {
                kind: holds.kind.clone(),
                years: car.years(),
                weight: f64::from(car.weight()),
            })
        });
        let extras = EXTRA_CARS.map(|flag| {
            let own = bodies.iter().filter(|(_, car)| car.flag == flag);
            let own = own.map(|(file, car)| Car {
                kind: stem(file).to_string(),
                years: car.years(),
                weight: f64::from(car.weight()),
            });
            own.collect()
        });
        Stock {
            extras,
            engines: engines.collect(),
            cars: cars.collect(),
            cargo: (cargo.iter())
                .map(|(_, cargo)| (cargo.name.clone(), cargo.car_type.clone()))
                .collect(),
        }
    }

    pub fn engine(&self, name: &str) -> Option<&Engine> {
        self.engines.iter().find(|engine| engine.name == name)
    }

    fn weighs(&self, kind: &str, year: u32) -> f64 {
        let mut cars = self.cars.iter();
        // The first of the kind that is built in the year (`0x0041e100`).
        let car =
            cars.find(|car| car.kind == kind && (car.years[0]..=car.years[1]).contains(&year));
        car.map_or(USUAL_CAR, |car| car.weight)
    }

    /// What a car with a cargo weighs that is loaded in a year.
    pub fn car(&self, cargo: &str, year: u32) -> f64 {
        let kind = self.cargo.get(cargo);
        self.weighs(kind.map_or(FREIGHT_CAR, String::as_str), year)
    }

    /// What the cars weigh that a train takes along for nothing.
    pub fn extra(&self, extras: Extras, year: u32) -> impl Iterator<Item = f64> + '_ {
        let there = [extras.caboose, extras.dining];
        let kinds = self.extras.iter().zip(there).filter(|(_, there)| *there);
        kinds.map(move |(cars, _)| of_the_year(cars, year))
    }

    /// What a car weighs that sows the land it passes.
    pub fn seeder(&self, year: u32) -> f64 {
        of_the_year(&self.extras[2], year)
    }

    /// What a car of goods weighs in a year, and one of passengers.
    pub fn usual_cars(&self, year: u32) -> [f64; 2] {
        [FREIGHT_CAR, EXPRESS_CAR].map(|kind| self.weighs(kind, year))
    }

    /// The boot input as text, for the session's digest.
    pub(crate) fn canonical(&self) -> String {
        let mut out = format!("pull {PULL_VERSION} {}\n", self.engines.len());
        for one in &self.engines {
            let numbers = [one.top_speed, one.weight, one.free, one.fiftieth, one.fuel];
            write!(out, "{:?} {:?}", one.name, one.power).unwrap();
            for number in numbers {
                write!(out, " {:x}", number.to_bits()).unwrap();
            }
            writeln!(out, " {} {}", one.gathers, one.reliability).unwrap();
        }
        for car in &self.cars {
            let [from, to] = car.years;
            writeln!(out, "{:?} {from} {to} {:x}", car.kind, car.weight.to_bits()).unwrap();
        }
        for (cargo, kind) in &self.cargo {
            writeln!(out, "{cargo:?} {kind:?}").unwrap();
        }
        out
    }
}

/// What events do to a company's trains of one power, and what the date does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outside {
    pub year: i32,
    pub power: f64,
    pub speed: f64,
    pub acceleration: f64,
    pub water: f64,
    pub sand: f64,
    pub oil: f64,
    /// Added to the class of reliability.
    pub reliability: i32,
    /// Added to what fuel costs.
    pub fuel: f64,
    /// What the bill for fuel is multiplied by, by the level of difficulty.
    pub kept: f64,
    /// Whether its trains use less of what they have less than half of, as the computer's do.
    pub eased: bool,
    /// What bad weather leaves of the speed of every train (`0x004b0929`).
    pub weather: f64,
}

impl Outside {
    /// A year without events.
    pub fn of_year(year: i32) -> Outside {
        Outside {
            year,
            power: 1.0,
            speed: 1.0,
            acceleration: 1.0,
            water: 1.0,
            sand: 1.0,
            oil: 1.0,
            reliability: 0,
            fuel: 0.0,
            kept: 1.0,
            eased: false,
            weather: 1.0,
        }
    }
}

/// 0.98 to the power of `times`, from squares and square roots.
fn fiftieths_off(times: f64) -> f64 {
    const WHOLE: usize = 12;
    const PARTS: usize = 24;
    static STEPS: OnceLock<[f64; WHOLE + PARTS]> = OnceLock::new();
    let steps = STEPS.get_or_init(|| {
        // 0.98 to the power of 2 to the power of index - PARTS.
        let mut steps = [0.98_f64; WHOLE + PARTS];
        for index in (0..PARTS).rev() {
            steps[index] = steps[index + 1].sqrt();
        }
        for index in PARTS + 1..WHOLE + PARTS {
            steps[index] = steps[index - 1] * steps[index - 1];
        }
        steps
    });
    let most = (1u64 << (WHOLE + PARTS)) - 1;
    let mut bits = (times.max(0.0) * (1u64 << PARTS) as f64) as u64;
    bits = bits.min(most);
    let mut product = 1.0;
    while bits != 0 {
        product *= steps[bits.trailing_zeros() as usize];
        bits &= bits - 1;
    }
    product
}

/// The angle whose tangent is `tangent`: halved three times with square roots, and
/// then its series.
fn angle(tangent: f64) -> f64 {
    let mut x = tangent;
    for _ in 0..3 {
        x /= 1.0 + (1.0 + x * x).sqrt();
    }
    let square = x * x;
    let series = 1.0 / 9.0 - square / 11.0;
    let series = 1.0 / 7.0 - square * series;
    let series = 1.0 / 5.0 - square * series;
    let series = 1.0 / 3.0 - square * series;
    8.0 * x * (1.0 - square * series)
}

/// The angle between two directions. One of more than a right angle is taken as what
/// it is more or less than half a turn: a train that has turned round is on straight
/// track (`0x004aaee0`).
fn turn(a: [f64; 2], b: [f64; 2]) -> f64 {
    let along = (a[0] * b[0] + a[1] * b[1]).abs();
    let across = (a[0] * b[1] - a[1] * b[0]).abs();
    if along == 0.0 && across == 0.0 {
        0.0
    } else if across <= along {
        angle(across / along)
    } else {
        QUARTER_TURN - angle(along / across)
    }
}

/// What a slope makes of a weight (`0x004a6f20`), `slope` in radians, upward above 0.
/// Without sand a climb counts twice.
fn lean(slope: f64, sand: bool) -> f64 {
    let mut slope = slope * SLOPE;
    if slope > 0.0 {
        if !sand {
            slope *= 2.0;
        }
        let part = slope / QUARTER_TURN * 24.5 + 1.0;
        part * part
    } else {
        (slope * 12.0 + 1.0).max(0.2)
    }
}

/// A piece of track of a way, as a train on it runs over it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Under {
    /// The angle it climbs with, in radians.
    pub slope: f64,
    /// The angles it makes with the pieces before and after it.
    pub bend: f64,
    /// The part of its speed a train keeps on it: less than 1 on a bridge.
    pub deck: f64,
}

/// Level and straight.
const PLAIN: Under = Under {
    slope: 0.0,
    bend: 0.0,
    deck: 1.0,
};

/// A way cut into pieces of track.
#[derive(Debug, Clone, PartialEq)]
pub struct Slopes {
    piece: f64,
    pieces: Vec<Under>,
}

impl Slopes {
    /// Of a way of a length: `at` tells the place, the rails' height and what a bridge
    /// leaves of a train's speed at a distance along it.
    pub fn of(length: f64, mut at: impl FnMut(f64) -> ([f64; 2], f64, f64)) -> Slopes {
        let count = (length / PIECE).ceil().max(1.0) as usize;
        let piece = length / count as f64;
        let ends: Vec<([f64; 2], f64)> = (0..=count)
            .map(|index| {
                let (place, height, _) = at((index as f64 * piece).min(length));
                (place, height)
            })
            .collect();
        let way = |index: usize| {
            let (a, b) = (ends[index].0, ends[index + 1].0);
            [b[0] - a[0], b[1] - a[1]]
        };
        let bend = |index: usize| {
            if index == 0 || index == count {
                0.0
            } else {
                turn(way(index - 1), way(index))
            }
        };
        let pieces = (0..count).map(|index| {
            let [x, z] = way(index);
            let run = (x * x + z * z).sqrt();
            let rise = ends[index + 1].1 - ends[index].1;
            let (_, _, deck) = at((index as f64 + 0.5) * piece);
            Under {
                // Where the way turns round within a piece it is no steeper for it.
                slope: angle(rise / run.max(piece / 2.0).max(f64::MIN_POSITIVE)),
                bend: bend(index) + bend(index + 1),
                deck,
            }
        });
        Slopes {
            pieces: pieces.collect(),
            piece: piece.max(f64::MIN_POSITIVE),
        }
    }

    /// As many pieces of track as are given, for a comparison with the original's.
    pub fn from_pieces(piece: f64, pieces: Vec<Under>) -> Slopes {
        Slopes { piece, pieces }
    }

    /// The mean of how steep its pieces are, up or down, in radians.
    pub fn steepness(&self) -> f64 {
        let all: f64 = self.pieces.iter().map(|piece| piece.slope.abs()).sum();
        all / self.pieces.len().max(1) as f64
    }

    fn index(&self, along: f64) -> usize {
        let last = self.pieces.len().saturating_sub(1);
        ((along / self.piece).max(0.0) as usize).min(last)
    }

    /// The piece at a distance along the way.
    pub fn at(&self, along: f64) -> Under {
        self.pieces.get(self.index(along)).copied().unwrap_or(PLAIN)
    }
}

/// What a train weighs and where: its locomotive and each car, with how far its middle
/// is behind the head.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Load {
    pub parts: Vec<(f64, f64)>,
    /// Whether a caboose is the last of them.
    pub caboose: bool,
}

impl Load {
    /// A locomotive with its tender and cars, each of `space` units.
    pub fn of(engine: &Engine, cars: impl IntoIterator<Item = f64>, space: f64) -> Load {
        let weights = std::iter::once(engine.weight).chain(cars);
        let place = |index: usize| (index as f64 + 0.5) * space;
        Load {
            parts: (weights.enumerate())
                .map(|(index, weight)| (weight, place(index)))
                .collect(),
            caboose: false,
        }
    }

    pub fn weight(&self) -> f64 {
        self.parts.iter().map(|(weight, _)| weight).sum()
    }

    fn cars_weight(&self) -> f64 {
        self.parts.iter().skip(1).map(|(weight, _)| weight).sum()
    }
}

/// What a train can reach where it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reach {
    /// By weight and slopes alone, in miles an hour.
    pub pulled: f64,
    /// How much bends take of it, before its speed is asked.
    bends: f64,
    /// What bridges leave of it.
    pub deck: f64,
    /// The mean slope under it by weight, in the rules' measure.
    lean: f64,
}

impl Reach {
    /// The part of it that bends take from a train at a speed (`0x004b0310`).
    pub fn bent(&self, speed: f64) -> f64 {
        const FAST: [(f64, f64); 6] = [
            (10.0, 0.4),
            (20.0, 0.6),
            (40.0, 0.75),
            (60.0, 0.9),
            (80.0, 1.1),
            (120.0, 1.3),
        ];
        let found = FAST.iter().find(|(below, _)| speed < *below);
        let part = found.map_or(1.5, |(_, part)| *part);
        (self.bends * part * 1.3 * 1.12).min(0.8)
    }

    /// The mean slope under the train by weight, in the measure of the rules: 0.18 of its
    /// angle in radians.
    pub fn lean(&self) -> f64 {
        self.lean
    }

    /// What a train at a speed can reach, in miles an hour.
    pub fn limit(&self, speed: f64) -> f64 {
        ((1.0 - self.bent(speed)) * self.pulled).max(1.0) * self.deck
    }
}

/// A locomotive at work: what it is, how old, and what events do to it.
#[derive(Debug, Clone, Copy)]
pub struct Puller<'a> {
    pub engine: &'a Engine,
    pub age: i32,
    pub outside: Outside,
}

impl Puller<'_> {
    /// What it reaches with a weight that drags like so many tons on level track
    /// (`0x004a7c10`).
    fn pulls(&self, drag: f64) -> f64 {
        let power = self.outside.power.max(0.02);
        let drag = (f64::from(self.age) * 0.005 + 1.0) * drag / power;
        let over = (drag - self.engine.free - self.engine.weight).max(0.0);
        let slower = fiftieths_off(over / self.engine.fiftieth);
        (slower * self.engine.top_speed * self.outside.speed).max(1.0)
    }

    /// What it reaches with cars of a weight on a long slope, `grade` its rise over
    /// its run.
    pub fn on_a_grade(&self, cars: f64, grade: f64) -> f64 {
        self.pulls((self.engine.weight + cars) * lean(angle(grade), true))
    }

    /// What it reaches with its head at a distance along a way.
    pub fn reach(&self, load: &Load, way: &Slopes, head: f64, sand: bool) -> Reach {
        let (mut drag, mut leans, mut decks) = (0.0, 0.0, 0.0);
        let (mut bends, mut most) = (0.0, 0.0_f64);
        for (weight, behind) in &load.parts {
            let under = way.at(head - behind);
            drag += weight * lean(under.slope, sand) * (1.0 + under.bend).min(1.5);
            leans += weight * under.slope * SLOPE;
            bends += under.bend;
            most = most.max(under.bend);
            decks += under.deck;
        }
        let count = load.parts.len().max(1) as f64;
        Reach {
            pulled: self.pulls(drag),
            bends: (bends / count * 0.65 + most * 0.35).max(most * 0.6),
            deck: (decks / count).max(0.1),
            lean: leans / load.weight().max(1.0),
        }
    }

    /// The speed after so many minutes at what a train can reach (`0x004b0310`).
    pub fn after(&self, speed: f64, limit: f64, lean: f64, minutes: f64, fails: bool) -> f64 {
        if speed < limit {
            let class = (self.engine.gathers as usize).min(DAYS.len() - 1);
            let mut days = DAYS[class] / self.outside.acceleration.max(0.01);
            if lean < 0.0 {
                days *= (lean * 30.0 + 1.0).max(0.1);
            }
            return (speed + minutes / DAY * limit / days).min(limit);
        }
        let mut slows = 2_052.0;
        if fails {
            slows *= 0.6;
        }
        slows *= match self.outside.year {
            1950.. => 0.5,
            1910.. => 0.6,
            1880.. => 0.8,
            1860.. => 1.0,
            _ => 1.1,
        };
        let slower = speed - (minutes / slows).min(1.0) * (speed - limit);
        if limit < 0.01 && slower < 0.1 {
            0.0
        } else {
            slower.max(limit)
        }
    }

    /// Runs on for so many minutes from a distance and a speed in miles an hour, to
    /// `until` at the most: where the train is then, and its speed.
    pub fn run(
        &self,
        load: &Load,
        way: &Slopes,
        train: &Haul,
        (from, speed): (f64, f64),
        until: f64,
        minutes: f64,
    ) -> (f64, f64) {
        /// The steps of a tick of a day: short enough to see every slope.
        const STEPS: u32 = 16;
        let step = minutes / f64::from(STEPS);
        let fails = train.trouble.is_some();
        let (mut at, mut speed) = (from, speed);
        let mut seen: Option<(usize, Reach)> = None;
        for _ in 0..STEPS {
            let piece = way.index(at);
            let reach = match seen {
                Some((known, reach)) if known == piece => reach,
                _ => self.reach(load, way, at, train.sand > 0.0),
            };
            seen = Some((piece, reach));
            let mut limit = reach.limit(speed) * self.outside.weather;
            if self.engine.power == Power::Steam && train.water <= 0.0 {
                limit /= 2.0;
            }
            if fails {
                limit = 0.0;
            }
            speed = self.after(speed, limit, reach.lean, step, fails);
            let left = until - at;
            let braking = left < train.brakes_over && !fails;
            if let Some(began) = train.approach.filter(|_| braking) {
                speed = speed.min((began * left / train.brakes_over).max(1.0));
            }
            at += speed * step * UNITS_PER_MPH_MINUTE;
            if at >= until {
                return (until, 0.0);
            }
        }
        (at, speed)
    }
}

/// Something that has gone wrong with a train.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Trouble {
    /// It will not run again.
    pub crash: bool,
    /// The minutes it has still to run out, and then to stand.
    pub runs_out: f64,
    pub stands: f64,
}

/// Declared: what a train should have left as it comes to the next tower or shed.
const LEFT: f64 = 0.12;

/// How many pieces of track so steep a train runs from one tower, or one shed, to the next
/// at the most. It fills up at the first where it is under [`LOW`], and so may pass one with
/// no more than that.
pub fn reach_of(puller: &Puller, serves: Serves, steepness: f64) -> f64 {
    let outside = &puller.outside;
    let used = match serves {
        Serves::Shed => OIL * outside.oil,
        Serves::Tower => {
            let steam = puller.engine.power == Power::Steam;
            let water = if steam { WATER * outside.water } else { 0.0 };
            water.max(SAND * steepness * outside.sand)
        }
    };
    (LOW - LEFT) / used.max(1e-6)
}

/// A train that is served on its way.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Served {
    /// The minutes it has still to stand there.
    left: f64,
    /// What the place has.
    supply: Supply,
}

/// What a train takes along, and what has gone wrong with it.
#[derive(Debug, Clone, PartialEq)]
pub struct Haul {
    /// The year its locomotive was bought.
    pub bought: i32,
    /// From 1, full, to 0.
    pub water: f64,
    pub sand: f64,
    pub oil: f64,
    /// Pieces of track run since the last bill for fuel, and since it was last looked
    /// at for a breakdown.
    billed: u32,
    looked: u32,
    /// Tons it left its last stop with.
    pub weight: f64,
    pub trouble: Option<Trouble>,
    /// The way it brakes over for a stop, in units: the game's, and so no part of the state's text.
    brakes_over: f64,
    /// How fast it was as its stop came near.
    approach: Option<f64>,
    /// Where it stopped on its way for what it lacks.
    service: Option<Served>,
}

impl Haul {
    pub fn new(bought: i32) -> Haul {
        Haul::braking_over(BRAKES_OVER, bought)
    }

    /// One that brakes over so many units for a stop, as its game's rules have it.
    pub fn braking_over(brakes_over: f64, bought: i32) -> Haul {
        Haul {
            brakes_over,
            bought,
            water: 1.0,
            sand: 1.0,
            oil: 1.0,
            billed: 0,
            looked: 0,
            weight: 0.0,
            trouble: None,
            approach: None,
            service: None,
        }
    }

    /// Another locomotive takes the place of the old one: bought in this year, with all it takes
    /// along (`0x004aefb0`).
    pub(crate) fn renew(&mut self, year: i32) {
        self.bought = year;
        (self.water, self.sand, self.oil) = (1.0, 1.0, 1.0);
    }

    /// The chance of a breakdown on each piece of track (`0x004ac460`).
    pub fn risk(&self, puller: &Puller, cars: f64) -> f64 {
        let age = puller.age;
        let mut risk = f64::from(age + 30) / 30.0 * 0.000_35;
        if age < 1 {
            risk *= 0.3;
        } else if age < 2 {
            risk *= 0.6;
        }
        risk *= (cars.trunc() + 150.0) / 200.0;
        if puller.engine.power == Power::Steam && self.water <= 0.0 {
            risk *= 1.2;
        }
        risk *= if self.oil < 0.01 { 3.0 } else { 2.0 - self.oil };
        let class = puller.engine.reliability as i32 + puller.outside.reliability;
        risk * RELIABILITY[class.clamp(0, 10) as usize] * 0.8 * 0.85
    }

    /// The train has come from one distance along its way to another: it has used up
    /// some of what it takes along, and `draw`, from 0 to 1, says whether it breaks
    /// down. `month` is that of the year, from 1, and `trains` how many there are. On the
    /// track of another company, `on_theirs`, it is half as likely (`0x004afdb0`).
    pub fn pass(
        &mut self,
        puller: &Puller,
        load: &Load,
        way: &Slopes,
        (from, to): (f64, f64),
        (month, trains, on_theirs): (u8, usize, bool),
        mut draw: impl FnMut() -> f64,
    ) {
        for piece in way.index(from)..way.index(to) {
            let slope = way.pieces[piece + 1].slope.abs();
            let eased = puller.outside.eased;
            let used = |full: f64, part: f64| {
                let part = if eased && full < 0.5 {
                    EASED * part
                } else {
                    part
                };
                (full - part).max(0.0)
            };
            if puller.engine.power == Power::Steam {
                self.water = used(self.water, WATER * puller.outside.water);
            }
            self.oil = used(self.oil, OIL * puller.outside.oil);
            self.sand = used(self.sand, SAND * slope * puller.outside.sand);
            self.billed += 1;
            self.looked += 1;
            if self.looked < LOOKED_AT {
                continue;
            }
            self.looked = 0;
            // Not in its first year, nor in the first half of the next.
            let new = puller.age <= 0 || puller.age == 1 && month < 7;
            if new || self.trouble.is_some() {
                continue;
            }
            let risk = self.risk(puller, load.cars_weight()) * f64::from(LOOKED_AT);
            let risk = if on_theirs { risk / 2.0 } else { risk };
            // `0x004ac6ad`.
            let risk = if load.caboose { risk / 2.0 } else { risk };
            if draw() < risk {
                let crash = puller.age > 3 && draw() < crashes(puller.outside.year, trains);
                self.trouble = Some(Trouble {
                    crash,
                    runs_out: RUNS_OUT,
                    stands: REPAIRED_IN,
                });
            }
        }
    }

    /// Notes how fast it is when its stop, so far ahead, has come near.
    pub fn nears(&mut self, left: f64, speed: f64) {
        if left >= self.brakes_over {
            self.approach = None;
        } else if self.approach.is_none() {
            self.approach = Some(speed);
        }
    }

    /// It leaves a stop.
    pub fn leaves(&mut self) {
        self.approach = None;
    }

    /// It has stood at a station for so many minutes and taken on what it lacks.
    /// `quicker` is how much less long all work takes than in 1850.
    pub fn serve(&mut self, minutes: f64, quicker: f64) {
        let part = |all: f64| minutes / (all * quicker.max(0.01));
        self.water = (self.water + part(FILL_WATER)).min(1.0);
        self.sand = (self.sand + part(FILL_WATER)).min(1.0);
        self.oil = (self.oil + part(FILL_OIL)).min(1.0);
    }

    /// Whether it is low on anything, and stops at the next place that has it.
    pub fn is_low(&self) -> bool {
        self.lacks(Supply::ALL)
    }

    /// Whether it is low on what a place has.
    pub fn lacks(&self, supply: Supply) -> bool {
        (supply.water && self.water.min(self.sand) < LOW) || (supply.oil && self.oil < LOW)
    }

    /// It has stopped on its way to take on what it is low on and the place has: at a tower
    /// it halts before and after, and at a shed before alone (`0x004acf90`, `0x004ad020`).
    /// A station that has both was taken for one after the other, with all four halts.
    pub fn stops_for_service(&mut self, quicker: f64, supply: Supply) {
        let fill = |has: bool, level: f64, all: f64, halts: f64| {
            if has && level < LOW {
                halts + (1.0 - level) * all * quicker
            } else {
                0.0
            }
        };
        let oils = if supply == Supply::ALL {
            2.0 * HALT
        } else {
            SHED_HALT
        };
        let water = self.water.min(self.sand);
        let water = fill(supply.water, water, FILL_WATER, 2.0 * HALT);
        self.service = Some(Served {
            left: water + fill(supply.oil, self.oil, FILL_OIL, oils),
            supply,
        });
    }

    /// Whether it stands at a station on its way.
    pub fn is_served(&self) -> bool {
        self.service.is_some()
    }

    /// It has stood there for so many minutes more.
    pub fn stands_for_service(&mut self, minutes: f64) {
        let Some(served) = &mut self.service else {
            return;
        };
        served.left -= minutes;
        let supply = served.supply;
        if served.left <= 0.0 {
            self.service = None;
            if supply.water && self.water.min(self.sand) < LOW {
                (self.water, self.sand) = (1.0, 1.0);
            }
            if supply.oil && self.oil < LOW {
                self.oil = 1.0;
            }
            self.approach = None;
        }
    }

    /// How long it has to stand for that, if anything is low.
    pub fn wants_service(&self, quicker: f64) -> f64 {
        let lacks = |level: f64, all: f64| {
            if level < LOW {
                (1.0 - level) * all * quicker
            } else {
                0.0
            }
        };
        let water = lacks(self.water.min(self.sand), FILL_WATER);
        water.max(lacks(self.oil, FILL_OIL))
    }

    /// Lets a train with trouble run out and stand for so many minutes. Whether it is
    /// over: it runs again, or it is gone.
    pub fn suffer(&mut self, minutes: f64) -> bool {
        let Some(trouble) = &mut self.trouble else {
            return false;
        };
        let runs = trouble.runs_out.min(minutes);
        trouble.runs_out -= runs;
        trouble.stands -= minutes - runs;
        if trouble.stands > 0.0 {
            return false;
        }
        if !trouble.crash {
            self.trouble = None;
        }
        true
    }

    /// What the pieces since the last bill cost in fuel (`0x004aead0`).
    pub fn bill(&mut self, puller: &Puller) -> f64 {
        let pieces = f64::from(std::mem::take(&mut self.billed));
        let older = f64::from(puller.age) / 100.0 + 1.0;
        let mut price = puller.engine.fuel + puller.outside.fuel;
        if price < 0.0 {
            price = 0.5;
        }
        older * older * pieces * self.weight * price * 0.031 * puller.outside.kept
    }

    /// Its state in a line's words, for the session's digest.
    pub(crate) fn canonical(&self) -> String {
        let mut out = format!("haul {} {} {}", self.bought, self.billed, self.looked);
        for number in [self.water, self.sand, self.oil, self.weight] {
            write!(out, " {:x}", number.to_bits()).unwrap();
        }
        if let Some(speed) = self.approach {
            write!(out, " near {:x}", speed.to_bits()).unwrap();
        }
        if let Some(Served { left, supply }) = self.service {
            write!(out, " served {:x}", left.to_bits()).unwrap();
            if supply != Supply::ALL {
                write!(out, " {} {}", supply.water, supply.oil).unwrap();
            }
        }
        if let Some(trouble) = self.trouble {
            let [runs, stands] = [trouble.runs_out, trouble.stands].map(f64::to_bits);
            write!(out, " trouble {} {runs:x} {stands:x}", trouble.crash).unwrap();
        }
        out
    }
}

/// What a year's upkeep is multiplied by for a locomotive's age, and where it has run
/// out of oil (`0x004aead0`).
pub fn older(age: i32, oil: f64) -> f64 {
    let older = f64::from(age) * 0.04 + 1.0;
    older * older * if oil > 0.01 { 1.0 } else { 3.0 }
}

/// The mean of [`older`] over so many years, with oil.
pub fn mean_age(years: i32) -> f64 {
    let all = (0..years.max(1)).map(|age| older(age, 1.0));
    all.sum::<f64>() / f64::from(years.max(1))
}

/// The part of breakdowns that end a train, by the year and the number of trains
/// (`0x004af8a0`).
fn crashes(year: i32, trains: usize) -> f64 {
    let base: f64 = match year {
        1970.. => 140.0,
        1920.. => 170.0,
        _ => 200.0,
    };
    let part = match trains {
        0..=20 => 1.0,
        21..=40 => 0.85,
        41..=80 => 0.7,
        81..=250 => 0.5,
        251..=500 => 0.3,
        501..=700 => 0.22,
        _ => 0.15,
    };
    ((base * part).trunc() * 0.7).trunc() / 1_000.0
}

/// How long it takes to unload and to load a train at a stop, in minutes
/// (`0x004adf30`, `0x004ac6d0`). The original varies the first by a quarter either way.
/// `None` is unloaded by a train that did not come here but was put here, and by one that
/// came in empty (`0x004ae0cc`).
pub fn at_the_station(unloaded: Option<f64>, cars: usize, quicker: f64) -> f64 {
    let unloading = unloaded.map_or(0.0, |loads| (3.0 + 4.0 * loads) * 1_152.0);
    let loading = match cars {
        0 => 0.0,
        cars => 8_064.0 + 3_456.0 * (cars - 1) as f64,
    };
    (unloading + loading) * quicker
}

/// How much less long work takes in a year than in 1850 (`0x00434130`).
pub fn quicker(year: i32) -> f64 {
    ((1.0 - f64::from(year - 1850) / 150.0) * 0.67 + 0.33).clamp(0.33, 1.0)
}

/// How a train that brakes over so many units goes over a way from rest to rest, on its own:
/// the minutes, and the fuel in dollars.
pub fn would_run(
    puller: &Puller,
    brakes_over: f64,
    cars: &[f64],
    way: &Slopes,
    length: f64,
    space: f64,
) -> (f64, f64) {
    let load = Load::of(puller.engine, cars.iter().copied(), space);
    let mut haul = Haul::braking_over(brakes_over, puller.outside.year - puller.age);
    haul.weight = load.weight();
    let (mut at, mut speed, mut minutes) = (0.0, 0.0, 0.0);
    // A train always moves on, by a mile an hour at the least.
    while at < length {
        haul.nears(length - at, speed);
        (at, speed) = puller.run(&load, way, &haul, (at, speed), length, DAY);
        minutes += DAY;
    }
    haul.billed = (length / PIECE).round() as u32;
    (minutes, haul.bill(puller))
}
