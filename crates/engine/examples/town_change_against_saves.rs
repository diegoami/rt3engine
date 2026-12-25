//! Holds the towns' monthly step of the original, as read from the program
//! (`docs/evidence/town-change-v1.md`), against saves that the original wrote (#494):
//!
//! ```sh
//! cargo run --release -p engine --example town_change_against_saves -- <install-root> <run>...
//! ```
//!
//! A run is a directory with `start.gms`, `month-1.gms` and `month-2.gms`; `--density` and
//! saves after the runs holds the scenario's density in each against its map's. It reads
//! files alone and starts no game.

use std::collections::BTreeMap;
use std::path::Path;

use engine::freight::{load, Class, Loaded};
use rt3_kit::{buildings, cities};

const SCENARIO: usize = 974;
const MONTH: f64 = 1.0 / 12.0;
const CLASSES: [Class; 3] = [Class::Industry, Class::Municipal, Class::House];

/// A building's record: the program's own object, by its offsets.
#[derive(Clone)]
struct Building {
    kind: usize,
    size: u32,
    place: [f64; 2],
    town: usize,
    next: u16,
    owner: u32,
    by_company: u32,
    in_editor: bool,
    year: u32,
}

struct Town {
    region: bool,
    size: f32,
    cells: u32,
    head: u16,
    name: String,
    /// Its place among the settlement's towns.
    index: usize,
}

struct Save {
    loaded: Loaded,
    year: u32,
    economy: usize,
    density: f32,
    towns: BTreeMap<usize, Town>,
    buildings: BTreeMap<u32, Building>,
}

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"))
}

fn half(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

fn read(path: &Path, home: &Path) -> Save {
    let loaded = load(path, home).unwrap_or_else(|error| panic!("{}: {error:?}", path.display()));
    assert!(loaded.missing.is_empty(), "{:?}", loaded.missing);
    let bytes = std::fs::read(path).expect("the save");
    let scenario = &bytes[SCENARIO..];
    let records = buildings::read(&bytes).expect("buildings");
    assert_eq!(records.records.len(), loaded.map.buildings.len());
    let placed = records.records.iter().zip(&loaded.map.buildings);
    let buildings = placed.map(|(record, placed)| {
        let data = &record.data;
        let one = Building {
            kind: placed.kind,
            size: placed.size,
            place: [placed.x, placed.z],
            town: usize::from(half(data, 0x26e)),
            next: half(data, 0x270),
            owner: word(data, 0x276),
            by_company: word(data, 0x29e),
            in_editor: data[0x390] != 0,
            year: word(data, 0x3d5),
        };
        (word(data, 0x2a4), one)
    });
    let buildings = buildings.collect();
    let records = cities::read(&bytes).expect("towns");
    let towns = records.records.iter().enumerate().map(|(index, record)| {
        let place = record.place().expect("a place");
        let town = Town {
            region: place.region,
            size: place.size,
            cells: place.cells,
            head: half(&record.data, 0x383),
            name: loaded.settlement.towns[index].name.clone(),
            index,
        };
        (record.slot, town)
    });
    Save {
        year: u32::from(half(scenario, 0xd)),
        economy: word(scenario, 0x2d) as usize,
        density: f32::from_bits(word(scenario, 0xbde)),
        towns: towns.collect(),
        buildings,
        loaded,
    }
}

fn range(size: f32) -> usize {
    let bounds = [62.5, 87.5, 117.5, 155.0];
    bounds.iter().filter(|b| size.trunc() >= **b).count()
}

/// How much of a class a town wants (`0x004234e0`), written anew from the program and not
/// taken from the engine.
fn wanted(save: &Save, town: &Town, class: Class) -> f64 {
    let part = f64::from(town.size) / 100.0 * f64::from(save.density);
    let index = match class {
        Class::House => 0,
        Class::Industry => 2,
        _ => 3,
    };
    if town.region {
        let share = [0.5, 0.0, 1.0, 0.0][index];
        part * share * [0.94, 0.97, 1.0, 1.03, 1.06][save.economy] * f64::from(town.cells) * 0.02
    } else {
        let share = [4.0, 0.0, 1.0, 0.9][index];
        let by_size = [
            [1.15, 1.08, 1.0, 1.0, 1.0],
            [0.0; 5],
            [0.85, 0.85, 0.92, 0.87, 0.8],
            [0.7, 0.85, 1.0, 1.15, 1.3],
        ][index][range(town.size)];
        part * share * by_size * [0.9, 0.95, 1.0, 1.05, 1.1][save.economy] * 5.0
    }
}

/// How many go and come in a month on average (`0x004235c0`), but that a building that
/// goes is not counted for those that come.
fn rates(want: f64, have: f64) -> (f64, f64) {
    let near = if (want - have).abs() <= 2.1 { 0.2 } else { 1.0 };
    let over = if have > want {
        1.0 - want / have.max(1.0)
    } else {
        0.0
    };
    let go = have * (MONTH / 9.0 * over * near + MONTH * 0.7 / 100.0);
    let lack = (MONTH / 9.0 * (want - have)).max(0.0);
    let lack = match lack {
        lack if near == 1.0 => lack,
        lack if lack <= 2.5 => lack * 0.65,
        lack if lack <= 4.0 => lack * 0.5,
        lack => lack * 0.2,
    };
    (go.min(have), lack + want * MONTH * 0.007)
}

/// The chance that a Poisson number is at most `count`.
fn at_most(count: usize, mean: f64) -> f64 {
    let mut term = (-mean).exp();
    let mut sum = term;
    for k in 1..=count {
        term *= mean / k as f64;
        sum += term;
    }
    sum
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [home, runs @ ..] = args.as_slice() else {
        eprintln!("usage: town_change_against_saves <install-root> <run>...");
        std::process::exit(2);
    };
    let (runs, saves) = match runs.iter().position(|arg| arg == "--density") {
        Some(at) => (&runs[..at], &runs[at + 1..]),
        None => (runs, &[][..]),
    };
    let mut refuted = Vec::new();
    for save in saves {
        density(Path::new(save), Path::new(home), &mut refuted);
    }
    let (mut means, mut counts) = ([0.0; 2], [0usize; 2]);
    let mut by_class = [[0.0; 2]; 3];
    for run in runs {
        let saves = ["start", "month-1", "month-2"]
            .map(|name| read(&Path::new(run).join(format!("{name}.gms")), Path::new(home)));
        println!(
            "== {}",
            Path::new(run).file_name().unwrap_or_default().display()
        );
        for pair in saves.windows(2) {
            let [before, after] = pair else {
                unreachable!()
            };
            step(
                before,
                after,
                &mut refuted,
                &mut means,
                &mut counts,
                &mut by_class,
            );
        }
    }
    println!("== all");
    for (class, [go, come]) in CLASSES.iter().zip(by_class) {
        println!("{class:?}: the rules give {go:.3} that go, {come:.3} that come");
    }
    println!("went {}, the rules give {:.2}", counts[0], means[0]);
    let (low, high) = (
        1.0 - counts[0]
            .checked_sub(1)
            .map_or(0.0, |n| at_most(n, means[0])),
        at_most(counts[0], means[0]),
    );
    println!("  as many or more: {low:.4}, as many or fewer: {high:.4}");
    if low < 0.005 || high < 0.005 {
        refuted.push("gone".to_string());
    }
    println!(
        "came {}, the rules give {:.2} at the most",
        counts[1], means[1]
    );
    let more = 1.0
        - counts[1]
            .checked_sub(1)
            .map_or(0.0, |n| at_most(n, means[1]));
    println!(
        "  as many or more: {more:.4}, as many or fewer: {:.4}",
        at_most(counts[1], means[1])
    );
    if more < 0.005 {
        refuted.push("new".to_string());
    }
    println!("refuted: {refuted:?}");
}

/// The density now against the map's, grown by the rate of its decade as each new year
/// begins (`0x0040a350`).
fn density(path: &Path, home: &Path, refuted: &mut Vec<String>) {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let bytes = std::fs::read(path).expect("a save");
    let Some(save) = rt3_kit::save::from_bytes(&bytes) else {
        println!("{name}: not read");
        return;
    };
    let map = home.join("maps").join(&save.source_map);
    let Ok(map) = std::fs::read(map.with_extension("gmp")) else {
        println!("{name}: its map {} is not there", save.source_map);
        return;
    };
    let float = |bytes: &[u8], at: usize| f32::from_bits(word(&bytes[SCENARIO..], at));
    let year = |bytes: &[u8], at: usize| u32::from(half(&bytes[SCENARIO..], at));
    let (start, now) = (year(&bytes, 5), year(&bytes, 0xd));
    let mut grown = float(&map, 0xbe2);
    for year in start + 1..=now {
        let decades = (year - start) / 10;
        let mut rate = float(&bytes, 0xbe6 + 4 * decades.min(4) as usize);
        if decades > 149 {
            rate = 0.0;
        } else if decades > 99 {
            rate *= 0.4;
        } else if decades > 69 {
            rate *= 0.75;
        }
        grown *= 1.0 + rate;
    }
    let held = float(&bytes, 0xbde);
    let off = (held / grown - 1.0).abs();
    println!("{name}: {start} to {now}, held {held}, by the rule {grown}");
    if off > 1e-5 {
        refuted.push(format!("density: {name}"));
    }
}

fn step(
    before: &Save,
    after: &Save,
    refuted: &mut Vec<String>,
    means: &mut [f64; 2],
    counts: &mut [usize; 2],
    by_class: &mut [[f64; 2]; 3],
) {
    let rules = &before.loaded.settlement;
    let class = |kind: usize| rules.traits[kind].class;
    let name = |kind: usize| before.loaded.map.kinds[kind].name.as_str();
    let mut expected = [0.0; 2];
    for (slot, town) in &before.towns {
        // Those a company built are not counted.
        let own = before
            .buildings
            .values()
            .filter(|b| b.town == *slot && b.by_company == 0);
        let own: Vec<&Building> = own.collect();
        for (place, one) in CLASSES.iter().enumerate() {
            let have: u32 = own
                .iter()
                .filter(|b| class(b.kind) == *one)
                .map(|b| b.size)
                .sum();
            let (go, mut come) = rates(wanted(before, town, *one), f64::from(have));
            // A town whose list has none that can be built passes industry over.
            let industries = &rules.towns[town.index].industries;
            let able = industries.iter().any(|(kind, _)| {
                rules.traits[*kind].allowed && rules.traits[*kind].first_year <= before.year as i32
            });
            let passed = *one == Class::Industry && !able;
            if passed {
                come = 0.0;
            }
            let go = if passed { 0.0 } else { go };
            by_class[place][0] += go;
            by_class[place][1] += come;
            expected[0] += go;
            expected[1] += come;
        }
        if after.towns[slot].size.to_bits() != town.size.to_bits() {
            refuted.push(format!("size: {}", town.name));
        }
    }
    if after.density.to_bits() != before.density.to_bits() {
        refuted.push("size: the density".to_string());
    }
    // A slot can be used again, so a building is its slot, kind and place.
    let same = |a: &Building, b: &Building| a.kind == b.kind && a.place == b.place;
    let gone = before
        .buildings
        .iter()
        .filter(|(id, b)| !after.buildings.get(id).is_some_and(|other| same(b, other)));
    let come = after
        .buildings
        .iter()
        .filter(|(id, b)| !before.buildings.get(id).is_some_and(|other| same(b, other)));
    let (gone, come): (Vec<_>, Vec<_>) = (gone.collect(), come.collect());
    for (at, count) in [gone.len(), come.len()].into_iter().enumerate() {
        means[at] += expected[at];
        counts[at] += count;
    }
    println!(
        "went {} ({:.2} by the rules), came {} ({:.2} at the most)",
        gone.len(),
        expected[0],
        come.len(),
        expected[1]
    );
    for (_, b) in &gone {
        let town = &before.towns[&b.town];
        println!(
            "  - {} of {} (size {}, built {})",
            name(b.kind),
            town.name,
            b.size,
            b.year
        );
        let may = b.owner == 0 && !b.in_editor && CLASSES.contains(&class(b.kind));
        if !may {
            refuted.push(format!("went: {}", name(b.kind)));
        }
    }
    for (id, b) in &come {
        let town = &after.towns[&b.town];
        let place = &rules.towns[town.index];
        let traits = &rules.traits[b.kind];
        println!(
            "  + {} in {} (size {}, region {})",
            name(b.kind),
            town.name,
            b.size,
            town.region
        );
        let mut wrong = Vec::new();
        if !CLASSES.contains(&traits.class) || (town.region && traits.class == Class::Municipal) {
            wrong.push("its class");
        }
        let alike = before
            .buildings
            .values()
            .filter(|o| o.town == b.town && o.kind == b.kind);
        if !town.region && traits.class != Class::House && alike.count() >= traits.most {
            wrong.push("too many of it");
        }
        if traits.first_year > before.year as i32 {
            wrong.push("its first year");
        }
        if traits.class == Class::Industry
            && !(traits.allowed
                && place
                    .industries
                    .iter()
                    .any(|(kind, chance)| *kind == b.kind && *chance > 0.0))
        {
            wrong.push("the town's list");
        }
        let looks = rules
            .models
            .iter()
            .filter(|m| m.kind == b.kind && m.size == b.size);
        if !looks
            .into_iter()
            .any(|m| m.styles >> place.style.min(31) & 1 == 1)
        {
            wrong.push("its style");
        }
        let cell = before.loaded.map.ground.cell_at(b.place[0], b.place[1]);
        if cell.and_then(|cell| rules.owners.get(cell)) != Some(&place.id) {
            wrong.push("its cell");
        }
        if !wrong.is_empty() {
            refuted.push(format!("came: {}: {}", name(b.kind), wrong.join(", ")));
        }
        // The chain of its town, from its head: only newer ones may stand before it.
        let mut at = u32::from(town.head);
        while at != **id {
            let newer = come
                .iter()
                .any(|(other, o)| **other == at && o.town == b.town);
            if !newer {
                refuted.push(format!(
                    "record: {} is not at its town's head",
                    name(b.kind)
                ));
                break;
            }
            at = u32::from(after.buildings[&at].next);
        }
        if (b.year, b.owner, b.by_company) != (after.year, 0, 0) {
            refuted.push(format!("record: {}: {} {}", name(b.kind), b.year, b.owner));
        }
    }
}
