//! Holds the ground a building keeps to itself, as read from the original's program
//! (`docs/evidence/town-change-v1.md`, *The ground of a building*), against saves that it
//! wrote (#494):
//!
//! ```sh
//! cargo run --release -p engine --example building_ground_against_saves -- <install-root> <run>...
//! cargo run --release -p engine --example building_ground_against_saves -- <install-root> --opening <save>...
//! ```
//!
//! A run is a directory with `start.gms`, `month-1.gms` and so on, a month apart: each
//! building that came is tried on the save before it, and the tries it took are counted from
//! its heading. With `--opening` all buildings that stand in a save are tried on each other. It reads files alone and starts no game, and
//! stops on a save that is missing or does not read.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use engine::freight::{load, Class, Loaded, CELL_UNITS};
use rt3_kit::typed::BuildingType;
use rt3_kit::{buildings, cities};

/// Quarters of a terrain cell across it, by which ground is kept.
const FINE: i64 = 4;
/// Bits of a footprint across a terrain cell, each of 3 × 3 samples.
const BITS: usize = 16;
/// How much the corners under a building may differ in height in a town.
const LEVEL: f32 = 100.0;

/// The tries a house and a municipal building take in a town by the rules: the mean, and how
/// far they spread. From 400 games of a year with them, before any run was looked at.
const TRIES: [(&str, Class, f64, f64); 2] = [
    ("tries of houses", Class::House, 6.11, 2.71),
    ("tries of municipal ones", Class::Municipal, 7.20, 3.10),
];
/// From so many on a building is turned by any angle, and they cannot be counted.
const MOST_TRIES: f64 = 26.0;

type Fine = (i64, i64);

fn stop(why: &str) -> ! {
    eprintln!("NOT COMPARED: {why}");
    std::process::exit(1);
}

/// The bodies of the building types by name: the places of their bits from the middle, in
/// sixteenths of a cell.
struct Bodies(HashMap<String, Vec<(f64, f64)>>);

impl Bodies {
    fn read(home: &Path) -> Bodies {
        let dir = home.join("Data").join("BuildingTypes");
        let mut all = HashMap::new();
        let entries = std::fs::read_dir(&dir).unwrap_or_else(|error| stop(&error.to_string()));
        for entry in entries {
            let path = entry.expect("an entry").path();
            if !path
                .extension()
                .is_some_and(|one| one.eq_ignore_ascii_case("bty"))
            {
                continue;
            }
            let data = std::fs::read(&path).expect("a type");
            let Ok(one) = BuildingType::parse(&path, &data) else {
                continue;
            };
            let Some(grid) = &one.grid else { continue };
            let (rows, cols) = (grid.rows() / 3, grid.cols() / 3);
            let set = |row: usize, col: usize| {
                let mut near = (0..9).map(|at| grid.get(row * 3 + at / 3, col * 3 + at % 3));
                near.any(|sample| sample == Some(1))
            };
            let mut bits = Vec::new();
            for row in 0..rows {
                for col in 0..cols {
                    if set(row, col) {
                        let from = |at: usize, all: usize| at as f64 - all as f64 / 2.0;
                        bits.push((from(col, cols), from(row, rows)));
                    }
                }
            }
            assert_eq!(rows % BITS, 0);
            for name in &one.names {
                all.entry(name.to_lowercase())
                    .or_insert_with(|| bits.clone());
            }
        }
        Bodies(all)
    }

    /// The quarters a building takes (`0x00419c33`): each bit turned by whole degrees and
    /// cut to its quarter.
    fn quarters(&self, building: &Building) -> BTreeSet<Fine> {
        let bits = self.0.get(&building.name).map_or(&[][..], Vec::as_slice);
        let turn = building.heading.rem_euclid(std::f64::consts::TAU);
        let (sin, cos) = turn.to_degrees().round().to_radians().sin_cos();
        let [x, z] = building.at.map(|at| at * FINE as f64);
        let one = |&(across, down): &(f64, f64)| {
            let right = across * cos - down * sin;
            let up = down * cos + across * sin;
            ((x + right / 4.0) as i64, (z + SIDE * up / 4.0) as i64)
        };
        bits.iter().map(one).collect()
    }
}

/// Rows of a footprint run against the map's.
const SIDE: f64 = -1.0;

#[derive(Clone)]
struct Building {
    name: String,
    kind: usize,
    at: [f64; 2],
    heading: f64,
    town: usize,
}

struct Save {
    loaded: Loaded,
    buildings: BTreeMap<u32, Building>,
    /// The towns alone, by their places among all, with their markers.
    towns: BTreeMap<usize, (String, bool, [f64; 2])>,
}

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"))
}

fn read(path: &Path, home: &Path) -> Save {
    let bytes =
        std::fs::read(path).unwrap_or_else(|error| stop(&format!("{}: {error}", path.display())));
    let loaded = load(path, home)
        .unwrap_or_else(|error| stop(&format!("{}: {}", path.display(), error.detail())));
    let records = buildings::read(&bytes).expect("buildings");
    let markers = buildings::read_markers(&bytes, &records).expect("markers");
    let mut all = BTreeMap::new();
    for ((record, marker), placed) in
        (records.records.iter().zip(&markers)).zip(&loaded.map.buildings)
    {
        let name = String::from_utf8_lossy(marker.nested[0]);
        let one = Building {
            name: name.trim_end_matches('\0').to_lowercase(),
            kind: placed.kind,
            at: [marker.position[0], marker.position[2]].map(|at| f64::from(at) / CELL_UNITS),
            heading: f64::from(marker.rotation[1]),
            town: buildings::town_slot(record).unwrap_or(0),
        };
        all.insert(word(&record.data, 0x2a4), one);
    }
    let records = cities::read(&bytes).expect("towns").records;
    let towns = records.iter().zip(&loaded.settlement.towns);
    let towns = towns.map(|(record, town)| {
        let one = (town.name.clone(), town.region, [town.x, town.z]);
        (record.slot, one)
    });
    Save {
        towns: towns.collect(),
        buildings: all,
        loaded,
    }
}

/// The streets of a town: a cross of four arms from its marker, with a square at each end
/// and two strips beside the middle (`0x0041fb00`).
fn streets(marker: [f64; 2], out: &mut BTreeSet<Fine>) {
    const ACROSS: [i64; 8] = [0, 1, 1, 1, 0, -1, -1, -1];
    const DOWN: [i64; 8] = [-1, -1, 0, 1, 1, 1, 0, -1];
    let [x, z] = marker.map(|at| (at * FINE as f64) as i64);
    let turn = (x + z) & 3;
    for step in 0..=42 {
        let wider = match step {
            31.. => 6,
            29.. => 4,
            27.. => 2,
            25.. => 1,
            _ => 0,
        };
        for way in [0, 2, 4, 6] {
            let side = (way + 2) & 7;
            let (mut before, mut after) = (wider, wider + 2);
            // By the turn, one side is a quarter wider.
            let later = match turn {
                0 => side == 0 || side == 6,
                1 => side == 4 || side == 6,
                2 => side == 2 || side == 4,
                _ => side == 0 || side == 2,
            };
            if later {
                after += 1;
            } else {
                before += 1;
            }
            let (x, z) = (x + ACROSS[way] * step, z + DOWN[way] * step);
            for aside in -before - 1..after {
                out.insert((x + ACROSS[side] * aside, z + DOWN[side] * aside));
            }
        }
    }
    for crossed in [false, true] {
        for along in -1..12 {
            for aside in 1..=6 {
                let (mut across, mut down) = if crossed {
                    (aside, along)
                } else {
                    (along, aside)
                };
                if turn == 2 || turn == 3 {
                    across = -across;
                }
                if turn == 1 || turn == 2 {
                    down = -down;
                }
                out.insert((x + across, z + down));
            }
        }
    }
}

/// The least and the most height of the corners of all cells a body lies in, by its
/// rectangle; `None` off the map.
fn heights(save: &Save, body: &BTreeSet<Fine>) -> Option<(f32, f32)> {
    let cells = || {
        body.iter()
            .map(|&(x, z)| (x.div_euclid(FINE), z.div_euclid(FINE)))
    };
    let (left, right) = (cells().map(|c| c.0).min()?, cells().map(|c| c.0).max()? + 1);
    let (top, bottom) = (cells().map(|c| c.1).min()?, cells().map(|c| c.1).max()? + 1);
    let land = &save.loaded.land;
    let mut out = (f32::MAX, f32::MIN);
    for row in top..=bottom {
        for col in left..=right {
            let inside = col >= 0 && row >= 0 && col < land.cols as i64 && row < land.rows as i64;
            if !inside {
                return None;
            }
            let one = land.heights[row as usize * land.cols + col as usize];
            out = (out.0.min(one), out.1.max(one));
        }
    }
    Some(out)
}

fn class(save: &Save, building: &Building) -> Class {
    save.loaded.settlement.traits[building.kind].class
}

#[derive(Default)]
struct Tally {
    tried: BTreeMap<&'static str, usize>,
    refuted: Vec<String>,
    /// Of each building that came in a town: its class and its tries.
    tries: Vec<(Class, f64)>,
}

/// The tries a building took: one quarter turn each, and none to three to begin with
/// (`0x00423438`).
fn tries(building: &Building) -> f64 {
    let turns = building.heading / std::f64::consts::FRAC_PI_2;
    match (turns - turns.round()).abs() < 2e-3 {
        true => turns.round(),
        false => MOST_TRIES,
    }
}

impl Tally {
    fn hold(&mut self, rule: &'static str, holds: bool, what: impl FnOnce() -> String) {
        *self.tried.entry(rule).or_default() += 1;
        if !holds {
            self.refuted.push(format!("{rule}: {}", what()));
        }
    }
}

/// All buildings of a save against each other. As a measure of what the rule can see, each is
/// then tried again two cells beside its place.
fn opening(save: &Save, bodies: &Bodies, tally: &mut Tally) {
    let mut taken: BTreeMap<Fine, u32> = BTreeMap::new();
    let mut unknown = BTreeSet::new();
    for (id, one) in &save.buildings {
        let body = bodies.quarters(one);
        if body.is_empty() {
            unknown.insert(one.name.clone());
            continue;
        }
        let on: BTreeSet<u32> = body
            .iter()
            .filter_map(|at| taken.get(at))
            .copied()
            .collect();
        tally.hold("apart", on.is_empty(), || {
            let others = on.iter().map(|other| &save.buildings[other].name);
            format!(
                "{} at {:?} on {:?}",
                one.name,
                one.at,
                others.collect::<Vec<_>>()
            )
        });
        for at in body.iter() {
            taken.insert(*at, *id);
        }
    }
    let (mut moved, mut on_others) = (0, 0);
    for (id, one) in &save.buildings {
        for aside in [[2.0, 0.0], [-2.0, 0.0], [0.0, 2.0], [0.0, -2.0]] {
            let mut other = one.clone();
            other.at = [one.at[0] + aside[0], one.at[1] + aside[1]];
            let body = bodies.quarters(&other);
            let hit = |at: &Fine| taken.get(at).is_some_and(|there| there != id);
            moved += 1;
            on_others += usize::from(body.iter().any(hit));
        }
    }
    println!("  without a body: {unknown:?}; moved aside, {on_others} of {moved} lie on others");
}

/// What came between two saves, on the ground of the one before.
fn came(before: &Save, after: &Save, bodies: &Bodies, tally: &mut Tally) {
    let mut taken = BTreeSet::new();
    let same = |a: &Building, b: &Building| a.name == b.name && a.at == b.at;
    for (id, one) in &before.buildings {
        // What went in the same step may have made room.
        let stays = after
            .buildings
            .get(id)
            .is_some_and(|other| same(one, other));
        if stays {
            taken.extend(bodies.quarters(one));
        }
    }
    let mut roads = BTreeSet::new();
    for (_, region, marker) in before.towns.values() {
        if !region {
            streets(*marker, &mut roads);
        }
    }
    for (id, one) in &after.buildings {
        let there = before.buildings.get(id);
        if there.is_some_and(|other| same(one, other)) {
            continue;
        }
        let (town, region, _) = &before.towns[&one.town];
        let body = bodies.quarters(one);
        let what = || format!("{} in {town} at {:?}", one.name, one.at);
        let port = before.loaded.settlement.traits[one.kind].at_shore;
        tally.hold("apart", body.is_disjoint(&taken), what);
        tally.hold("streets", body.is_disjoint(&roads), what);
        if !region && !port {
            tally.tries.push((class(before, one), tries(one)));
            let spread = heights(before, &body).map(|(low, high)| high - low);
            tally.hold(
                "level",
                spread.is_some_and(|spread| spread <= LEVEL),
                || format!("{}: {spread:?}", what()),
            );
        }
        taken.extend(body);
    }
}

fn months_of(run: &Path) -> usize {
    let there = |month: &usize| run.join(format!("month-{month}.gms")).exists();
    let months = (1..).take_while(there).count();
    let entries = std::fs::read_dir(run);
    let entries = entries.unwrap_or_else(|error| stop(&format!("{}: {error}", run.display())));
    let names = entries.map(|entry| entry.expect("an entry").file_name());
    let saves = names.filter(|name| name.to_string_lossy().starts_with("month-"));
    let count = saves.count();
    if months == 0 || count != months {
        stop(&format!(
            "{}: {count} months, {months} in a row",
            run.display()
        ));
    }
    months
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [home, runs @ ..] = args.as_slice() else {
        eprintln!(
            "usage: building_ground_against_saves <install-root> <run>... | --opening <save>..."
        );
        std::process::exit(2);
    };
    let home = Path::new(home);
    let bodies = Bodies::read(home);
    let mut tally = Tally::default();
    if let Some((_, saves)) = runs
        .split_first()
        .filter(|(first, _)| *first == "--opening")
    {
        for save in saves {
            println!("== {save}");
            opening(&read(Path::new(save), home), &bodies, &mut tally);
        }
    } else {
        for run in runs {
            let run = Path::new(run);
            let months = months_of(run);
            println!("== {}: {months} months found", run.display());
            let mut before = read(&run.join("start.gms"), home);
            for month in 1..=months {
                let after = read(&run.join(format!("month-{month}.gms")), home);
                came(&before, &after, &bodies, &mut tally);
                before = after;
            }
        }
    }
    println!("== all");
    for (rule, class, mean, spread) in TRIES {
        let own = tally.tries.iter().filter(|(one, _)| *one == class);
        let own: Vec<f64> = own.map(|(_, tries)| *tries).collect();
        if own.is_empty() {
            continue;
        }
        let count = own.len() as f64;
        let seen = own.iter().sum::<f64>() / count;
        // The middle 99 % of means of so many.
        let slack = 2.576 * spread / count.sqrt();
        println!("{rule}: the mean of {count} is {seen:.2}, by the rules {mean} ± {slack:.2}");
        tally.hold(rule, (seen - mean).abs() <= slack, || format!("{seen:.2}"));
    }
    for (rule, tried) in &tally.tried {
        let own = |one: &&String| one.starts_with(&format!("{rule}: "));
        let refuted = tally.refuted.iter().filter(own).count();
        println!("{rule}: tried {tried} times, refuted {refuted} times");
    }
    for one in &tally.refuted {
        println!("REFUTED {one}");
    }
}
