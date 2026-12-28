//! Holds the rules of [`engine::pull`] against the trains in saves of the original
//! (`docs/evidence/train-movement-v1.md`): what each could reach where it was, what it
//! had used of water, oil and fuel, and its upkeep by age.
//!
//! `train_motion_against_saves <install-root> <save>...`

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;

use engine::pull::{older, Load, Outside, Puller, Slopes, Stock, Under};
use rt3_kit::calendar;
use rt3_kit::rail::{self, BridgeKind, TrackStructure};
use rt3_kit::typed::{scan_family, Locomotive};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [home, saves @ ..] = args.as_slice() else {
        eprintln!("usage: train_motion_against_saves <install-root> <save>...");
        return ExitCode::from(2);
    };
    let stock = match Stock::read(Path::new(home)) {
        Ok(stock) => stock,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(1);
        }
    };
    let upkeep = upkeep(Path::new(home));
    for save in saves {
        let read = std::fs::read(save).ok();
        let Some(found) = read.and_then(|bytes| readings(&bytes, &stock, &upkeep)) else {
            eprintln!("{save}: a part of it does not read");
            continue;
        };
        println!("{save}: {} trains", found.len());
        for one in found {
            print!(
                "  {:14} age {:3} {:3.0} t, {:5.1} mph",
                one.locomotive, one.age, one.weight, one.speed
            );
            if let Some([saved, rule]) = one.reach {
                print!(": it could reach {saved:7.3}, the rule {rule:7.3}");
            }
            if let Some([saved, rule]) = one.slope {
                print!("; slope {saved:8.5}, {rule:8.5}");
            }
            if !one.upkeep.is_empty() {
                let most = one.upkeep.iter().copied().fold(0.0, f64::max);
                let years = one.upkeep.len();
                print!(
                    "; upkeep of {years} whole years off by {:.3} % at most",
                    most * 100.0
                );
            }
            println!();
        }
    }
    ExitCode::SUCCESS
}

fn float(bytes: &[u8], at: usize) -> Option<f64> {
    let word = bytes.get(at..at + 4)?.try_into().ok()?;
    Some(f64::from(f32::from_le_bytes(word)))
}

fn word(bytes: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

/// A train of a save beside what the rules make of it.
#[derive(Debug)]
pub struct Reading {
    pub locomotive: String,
    pub age: i32,
    pub weight: f64,
    pub speed: f64,
    /// What it could reach where it was asked last, in the save and by the rule, and the
    /// slope under it likewise. `None` for a train that stands.
    pub reach: Option<[f64; 2]>,
    pub slope: Option<[f64; 2]>,
    /// How far each whole year's upkeep is from the rule, as a part of it.
    pub upkeep: Vec<f64>,
}

/// A piece of track as the rules see it, over which a train goes from its first end to
/// its second.
struct Piece {
    axis: [f64; 2],
    slope: f64,
    ends: [Option<u32>; 2],
    deck: f64,
}

fn pieces(bytes: &[u8]) -> Option<BTreeMap<u32, Piece>> {
    let mut found = BTreeMap::new();
    for record in rail::track(bytes)?.records {
        let (print, state) = (rail::track_footprint(&record)?, rail::track_state(&record)?);
        let axis = print.axis();
        let rise = f64::from(state.rail_height[1] - state.rail_height[0]);
        let deck = match state.structure {
            TrackStructure::Bridge(BridgeKind::Steel) => 0.75,
            TrackStructure::Bridge(BridgeKind::Suspension) => 0.9,
            TrackStructure::Bridge(BridgeKind::Wood) => 0.5,
            _ => 1.0,
        };
        let slope = (rise / axis[0].hypot(axis[1])).atan();
        let ends = state.neighbors;
        let slot = u32::try_from(record.slot).ok()?;
        found.insert(
            slot,
            Piece {
                axis,
                slope,
                ends,
                deck,
            },
        );
    }
    Some(found)
}

/// The yearly upkeep of each locomotive of an installation.
pub fn upkeep(home: &Path) -> BTreeMap<String, f64> {
    let engines = scan_family(&home.join("Data/EngineTypes"), "lco", Locomotive::parse);
    let all = engines.records.into_iter();
    all.map(|(_, one)| (one.name.clone(), f64::from(one.yearly_upkeep())))
        .collect()
}

/// Every train of a save.
pub fn readings(
    bytes: &[u8],
    stock: &Stock,
    upkeep: &BTreeMap<String, f64>,
) -> Option<Vec<Reading>> {
    let year = i32::from(calendar::read(bytes)?.current.year);
    let trains = rail::trains(bytes)?;
    if trains.records.is_empty() {
        return Some(Vec::new());
    }
    let (cars, track) = (rail::cars(bytes)?, pieces(bytes)?);
    let consists = rail::train_consists(&trains, &cars)?;
    let mut found = Vec::new();
    for (record, consist) in trains.records.iter().zip(&consists) {
        let data = &record.data;
        let key = String::from_utf8_lossy(consist.first()?.type_id).to_ascii_lowercase();
        let Some(engine) = stock
            .engines
            .iter()
            .find(|one| one.id.eq_ignore_ascii_case(&key))
        else {
            eprintln!("  {key}: not in the installation");
            continue;
        };
        let age = year - word(data, 0xd4)?;
        let (mut unders, mut weights) = (Vec::new(), Vec::new());
        for vehicle in consist {
            let car = cars
                .records
                .iter()
                .find(|car| car.slot == vehicle.car_slot)?;
            weights.push(float(&car.data, 0x394)?);
            let forward = word(&car.data, 0x35a)? == 0;
            let under = u32::try_from(word(&car.data, 0x356)?).ok();
            let under = under.and_then(|slot| track.get(&slot));
            unders.push(under.map_or(
                Under {
                    slope: 0.0,
                    bend: 0.0,
                    deck: 1.0,
                },
                |piece| {
                    let bend = piece
                        .ends
                        .iter()
                        .flatten()
                        .filter_map(|slot| track.get(slot));
                    let angle = |other: &Piece| {
                        let ([a, b], [c, d]) = (piece.axis, other.axis);
                        let along = (a * c + b * d).abs();
                        (a * d - b * c).abs().atan2(along)
                    };
                    Under {
                        slope: if forward { -piece.slope } else { piece.slope },
                        bend: bend.map(angle).sum(),
                        deck: piece.deck,
                    }
                },
            ));
        }
        // Each vehicle on a piece of its own, the last one first.
        let count = unders.len();
        unders.reverse();
        let slopes = Slopes::from_pieces(1.0, unders);
        let parts = weights.iter().enumerate();
        let load = Load {
            caboose: false,
            parts: parts
                .map(|(index, weight)| (*weight, index as f64))
                .collect(),
        };
        let puller = Puller {
            engine,
            age,
            outside: Outside::of_year(year),
        };
        let sand = float(data, 0xe4)? > 0.0;
        let reach = puller.reach(&load, &slopes, count as f64 - 0.5, sand);
        let speed = float(data, 0xcc)?;
        let (saved, lean) = (float(data, 0x55)?, float(data, 0x1a7)?);
        // The upkeep of its last whole years against the rule.
        let model = upkeep.get(&engine.id);
        let years = (1..10).take_while(|ago| age - ago > 0);
        let off = years.filter_map(|ago| {
            let own = -float(data, 0x131 + 4 * ago as usize)?;
            Some((own / (*model? * older(age - ago, 1.0)) - 1.0).abs())
        });
        let runs = saved > 0.0;
        found.push(Reading {
            age,
            weight: load.weight(),
            speed,
            reach: runs.then(|| [saved, reach.limit(speed)]),
            slope: runs.then(|| [lean, reach.lean()]),
            upkeep: off.collect(),
            locomotive: key,
        });
    }
    Some(found)
}
