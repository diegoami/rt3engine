//! Holds the towns' monthly step of the original, as read from the program
//! (`docs/evidence/town-change-v1.md`), against saves that the original wrote (#494):
//!
//! ```sh
//! cargo run --release -p engine --example town_change_against_saves -- <install-root> <run>...
//! ```
//!
//! A run is a directory with `start.gms`, `month-1.gms`, `month-2.gms` and so on, a month
//! apart; `--density` and saves after the runs holds the scenario's density in each against
//! its map's. `--engine` before the runs runs the engine's own step from their start, 400
//! times, and holds what it gives against what they had. It reads files alone and starts no
//! game of the original.

use std::collections::BTreeMap;
use std::path::Path;

use engine::freight::{load, Class, Freight, Loaded, Plan, Wider, CELL_UNITS};
use rt3_kit::{buildings, calendar, cities, rail};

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
    /// In the order of `loaded`'s buildings.
    order: Vec<u32>,
    /// The middles of the pieces of track, in terrain cells.
    track: Vec<[f64; 2]>,
    /// The scenario's first year, the year and the month, from 1.
    first: u32,
    year: u32,
    month: u32,
    growth: [f32; 5],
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
    let buildings: Vec<(u32, Building)> = buildings.collect();
    let order = buildings.iter().map(|(id, _)| *id).collect();
    let buildings = buildings.into_iter().collect();
    let track = rail::track(&bytes).expect("track");
    let track = track.records.iter().filter_map(rail::track_footprint);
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
    let date = calendar::read(&bytes).expect("a date").current;
    Save {
        order,
        track: track
            .map(|one| one.anchor.map(|at| f64::from(at) / CELL_UNITS))
            .collect(),
        first: u32::from(half(scenario, 5)),
        year: u32::from(half(scenario, 0xd)),
        month: u32::from(date.month),
        growth: loaded.growth,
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
        eprintln!("usage: town_change_against_saves <install-root> [--engine] <run>... [--density <save>...]");
        std::process::exit(2);
    };
    let (by_engine, runs) = match runs.first() {
        Some(first) if first == "--engine" => (true, &runs[1..]),
        _ => (false, runs),
    };
    let (runs, saves) = match runs.iter().position(|arg| arg == "--density") {
        Some(at) => (&runs[..at], &runs[at + 1..]),
        None => (runs, &[][..]),
    };
    let mut refuted = Vec::new();
    for save in saves {
        density(Path::new(save), Path::new(home), &mut refuted);
    }
    if runs.is_empty() {
        println!("{} saves; refuted: {refuted:?}", saves.len());
        return;
    }
    let mut tally = Tally::default();
    let mut seen = Vec::new();
    for run in runs {
        let path = |name: String| Path::new(run).join(format!("{name}.gms"));
        let mut before = read(&path("start".to_string()), Path::new(home));
        let of_run = tally.counts;
        let last = months_of(Path::new(run));
        let hash = sha256(&path("start".to_string()));
        println!("== {run}: {last} months found, start.gms {hash}");
        let mut months = 0;
        while months < last {
            months += 1;
            let after = read(&path(format!("month-{months}")), Path::new(home));
            step(&before, &after, &mut refuted, &mut tally);
            before = after;
        }
        let mut counts = tally.counts;
        for (class, was) in counts.iter_mut().zip(of_run) {
            (class[0], class[1]) = (class[0] - was[0], class[1] - was[1]);
        }
        println!("{months} months: went and came, by class {counts:?}");
        seen.push((run.as_str(), months, counts));
    }
    println!("== all, against the rules");
    for (place, class) in CLASSES.iter().enumerate() {
        let ([go, come], [went, came]) = (tally.means[place], tally.counts[place]);
        // As many or more, and as many or fewer.
        let more =
            |count: usize, mean| count.checked_sub(1).map_or(1.0, |n| 1.0 - at_most(n, mean));
        let (went_more, went_fewer) = (more(went, go), at_most(went, go));
        let came_more = more(came, come);
        println!(
            "{class:?}: went {went}, the rules give {go:.2} (as many or more {went_more:.4}, \
             or fewer {went_fewer:.4}); came {came}, at the most {come:.2} (as many or more \
             {came_more:.4}, or fewer {:.4})",
            at_most(came, come)
        );
        if went_more < 0.005 || went_fewer < 0.005 {
            refuted.push(format!("gone: {class:?}"));
        }
        if came_more < 0.005 {
            refuted.push(format!("new: {class:?}"));
        }
    }
    if by_engine {
        against_the_engine(Path::new(home), &seen, &mut refuted);
    }
    for (rule, tried) in &tally.tried {
        let one = |refuted: &&String| refuted.starts_with(&format!("{rule}:"));
        let failed = refuted.iter().filter(one).count();
        println!("{rule}: tried {tried} times, refuted {failed} times");
    }
    println!("refuted: {refuted:?}");
}

fn sha256(path: &Path) -> String {
    let bytes =
        std::fs::read(path).unwrap_or_else(|error| stop(&format!("{}: {error}", path.display())));
    let hash = rt3_kit::save::sha256(&bytes);
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Stops the program: what it was given cannot be compared.
fn stop(why: &str) -> ! {
    eprintln!("NOT COMPARED: {why}");
    std::process::exit(1);
}

/// The last month a run has a save of. All before it must be there.
fn months_of(run: &Path) -> usize {
    let entries = match std::fs::read_dir(run) {
        Ok(entries) => entries,
        Err(error) => stop(&format!("{}: {error}", run.display())),
    };
    let names = entries.map(|entry| entry.expect("an entry").file_name());
    let names: Vec<String> = names.filter_map(|name| name.into_string().ok()).collect();
    let month = |name: &String| {
        name.strip_prefix("month-")?
            .strip_suffix(".gms")?
            .parse()
            .ok()
    };
    let last: usize = names.iter().filter_map(month).max().unwrap_or(0);
    if last == 0 {
        stop(&format!("{}: no month-1.gms", run.display()));
    }
    let wanted = (1..=last).map(|month| format!("month-{month}.gms"));
    for name in wanted.chain(["start.gms".to_string()]) {
        if !names.contains(&name) {
            stop(&format!(
                "{}: no {name}, and a month-{last}.gms",
                run.display()
            ));
        }
    }
    last
}

/// What the rules give and what the saves had, by class: gone, and come.
#[derive(Default)]
struct Tally {
    /// How often each rule was tried.
    tried: BTreeMap<&'static str, usize>,
    means: [[f64; 2]; 3],
    counts: [[usize; 2]; 3],
}

const SEEDS: u64 = 400;
const SUMS: usize = 10_000;

/// Runs the engine's step from the start of the first run and holds the sums of as many
/// games as there are runs against what these had.
fn against_the_engine(
    home: &Path,
    runs: &[(&str, usize, [[usize; 2]; 3])],
    refuted: &mut Vec<String>,
) {
    let Some((first, ..)) = runs.first() else {
        return;
    };
    let start = read(&Path::new(first).join("start.gms"), home);
    let of = |save: &Save| -> Vec<(u32, usize, [f64; 2])> {
        let all = save.buildings.iter();
        all.map(|(id, one)| (*id, one.kind, one.place)).collect()
    };
    for (run, ..) in &runs[1..] {
        let other = read(&Path::new(run).join("start.gms"), home);
        if of(&other) != of(&start) || other.density.to_bits() != start.density.to_bits() {
            stop(&format!(
                "--engine: {run} starts from another game than {first}"
            ));
        }
    }
    let most = runs.iter().map(|(_, months, _)| *months).max().unwrap_or(0);
    let threads = std::thread::available_parallelism().map_or(1, |count| count.get() as u64);
    // By seed, and in it by the months gone by.
    let mut games: Vec<(u64, Vec<[[usize; 2]; 3]>)> = std::thread::scope(|scope| {
        let start = &start;
        let some = |part| (0..SEEDS).filter(move |seed| seed % threads == part);
        let workers = (0..threads).map(|part| {
            scope.spawn(move || {
                let games = some(part).map(|seed| (seed, play(start, seed, most)));
                games.collect::<Vec<_>>()
            })
        });
        let workers: Vec<_> = workers.collect();
        let played = workers
            .into_iter()
            .flat_map(|one| one.join().expect("played"));
        played.collect()
    });
    games.sort_by_key(|(seed, _)| *seed);
    let hash = sha256(&Path::new(first).join("start.gms"));
    println!("== all, against {SEEDS} games of the engine from {first}/start.gms {hash}");
    let mut state = 0u64;
    let mut any = || {
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mixed = (state ^ (state >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        ((mixed ^ (mixed >> 29)) % SEEDS) as usize
    };
    let sums: Vec<[[usize; 2]; 3]> = (0..SUMS)
        .map(|_| {
            let mut sum = [[0; 2]; 3];
            for (_, months, _) in runs {
                let game = &games[any()].1;
                add(&mut sum, &game[*months]);
            }
            sum
        })
        .collect();
    let mut seen = [[0; 2]; 3];
    for (.., counts) in runs {
        add(&mut seen, counts);
    }
    for (place, class) in CLASSES.iter().enumerate() {
        for (way, name) in ["went", "came"].iter().enumerate() {
            let mut all: Vec<usize> = sums.iter().map(|sum| sum[place][way]).collect();
            all.sort_unstable();
            let count = seen[place][way];
            let mean = all.iter().sum::<usize>() as f64 / SUMS as f64;
            // The middle 99 %: 50 of 10,000 lie beyond either end.
            let (low, high) = (all[SUMS / 200], all[SUMS - 1 - SUMS / 200]);
            let out = !(low..=high).contains(&count);
            println!("{class:?} {name} {count}, the engine {mean:.1}, from {low} to {high}");
            if out {
                refuted.push(format!("engine: {class:?} {name}"));
            }
        }
    }
}

fn add(sum: &mut [[usize; 2]; 3], other: &[[usize; 2]; 3]) {
    for (sum, other) in sum.iter_mut().flatten().zip(other.iter().flatten()) {
        *sum += other;
    }
}

/// What went and came in a game of the engine from a save's buildings, sizes and density,
/// after each month.
fn play(start: &Save, seed: u64, months: usize) -> Vec<[[usize; 2]; 3]> {
    let mut freight = Freight::new(start.loaded.map.clone(), seed, 0).expect("freight");
    let mut plan = Plan {
        growth: start.growth,
        seed,
        ..start.loaded.plan_as_it_is()
    };
    plan.rules.density = f64::from(start.density);
    let traits = plan.rules.traits.clone();
    // The clock of a model starts in January.
    for _ in 1..start.month {
        freight.advance_month();
    }
    freight.plan_towns(plan);
    assert!(freight.let_towns_change(1));
    let record = |building: usize| start.order.get(building).map(|id| &start.buildings[id]);
    let by_company = |building| record(building).is_some_and(|one| one.by_company != 0);
    let owned = |building| record(building).is_some_and(|one| one.owner != 0 || one.in_editor);
    let clear = |_: usize, at: [f64; 2]| !near_track(start, at, 1.5);
    let mut all = vec![[[0; 2]; 3]];
    let (mut year, mut month) = (start.year, start.month);
    for _ in 0..months {
        freight.advance_month();
        month += 1;
        if month > 12 {
            (year, month) = (year + 1, 1);
            freight.towns_year((year - start.first) as i32, true);
        }
        let changed = freight.change_towns(&Wider {
            by_company: &by_company,
            owned: &owned,
            clear: &clear,
        });
        let mut sum = *all.last().expect("the start");
        for (way, buildings) in [changed.gone, changed.come].iter().enumerate() {
            for building in buildings {
                let class = traits[freight.map().buildings[*building].kind].class;
                let place = CLASSES.iter().position(|one| *one == class);
                sum[place.expect("a town's")][way] += 1;
            }
        }
        all.push(sum);
    }
    all
}

/// Whether a place is so near to a piece of track, in terrain cells.
fn near_track(save: &Save, at: [f64; 2], cells: f64) -> bool {
    let near = |one: &[f64; 2]| (one[0] - at[0]).hypot(one[1] - at[1]) < cells;
    save.track.iter().any(near)
}

/// The density now against the map's, grown by the rate of its decade as each new year
/// begins (`0x0040a350`).
fn density(path: &Path, home: &Path, refuted: &mut Vec<String>) {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let bytes =
        std::fs::read(path).unwrap_or_else(|error| stop(&format!("{}: {error}", path.display())));
    let Some(save) = rt3_kit::save::from_bytes(&bytes) else {
        stop(&format!("{}: not a save that reads", path.display()));
    };
    let map = home.join("maps").join(&save.source_map);
    let Ok(map) = std::fs::read(map.with_extension("gmp")) else {
        stop(&format!("{name}: its map {} is not there", save.source_map));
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

fn step(before: &Save, after: &Save, refuted: &mut Vec<String>, tally: &mut Tally) {
    let (from, to) = (
        before.year * 12 + before.month,
        after.year * 12 + after.month,
    );
    assert_eq!(to, from + 1, "a month apart");
    let new_year = after.year > before.year;
    let mut tried = |rule, times| *tally.tried.entry(rule).or_default() += times;
    tried("size", before.towns.len());
    tried("density", 1);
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
            tally.means[place][0] += go;
            tally.means[place][1] += come;
            expected[0] += go;
            expected[1] += come;
        }
        let grown = f64::from(after.towns[slot].size) / f64::from(town.size) - 1.0;
        let industries = own.iter().any(|b| class(b.kind) == Class::Industry);
        let limits = match (town.region, industries) {
            _ if !new_year => 0.0..=0.0,
            (_, false) => 0.0..=if town.region { 0.05 } else { 0.07 },
            (true, _) => -0.035..=0.05,
            (false, _) => -0.049..=0.07,
        };
        // A town of size 0 has nothing to grow by; what single precision leaves is allowed.
        let slack = if new_year { 1e-5 } else { 0.0 };
        if grown.is_finite() && !(limits.start() - slack..=limits.end() + slack).contains(&grown) {
            refuted.push(format!("size: {} by {grown:.5}", town.name));
        }
        if new_year && grown != 0.0 {
            println!(
                "  {}: {} grown by {:.3} %",
                town.name,
                town.size,
                grown * 100.0
            );
        }
    }
    let decade = ((after.year - before.first) / 10).min(4) as usize;
    let rate = if new_year { before.growth[decade] } else { 0.0 };
    let off = f64::from(after.density) / f64::from(before.density) / (1.0 + f64::from(rate)) - 1.0;
    if off.abs() > if new_year { 1e-5 } else { 0.0 } {
        refuted.push(format!("density: {} to {}", before.density, after.density));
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
    tried("went", gone.len());
    for rule in ["came", "record", "clear"] {
        tried(rule, come.len());
    }
    for (way, all) in [&gone, &come].into_iter().enumerate() {
        for (_, one) in all {
            let place = CLASSES.iter().position(|other| *other == class(one.kind));
            if let Some(place) = place {
                tally.counts[place][way] += 1;
            }
        }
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
        if near_track(before, b.place, 1.0) {
            refuted.push(format!("clear: {}", name(b.kind)));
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
