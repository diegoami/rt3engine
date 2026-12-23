//! Runs a railway of the original's over the freight model and sets what its trains
//! bring beside the companies' ledgers, year by year (`docs/evidence/express-v1.md`,
//! *A railway of the original*).
//!
//! `express_railway_against_save <install-root> <save> [seeds] [--cargo]
//! [--all-at-once]`: the save's buildings, stations and trains are put on its own map
//! when the save says they were built or bought, from the game's first year on. A train
//! goes from stop to stop at its company's mean speed of the year, and takes what the
//! original takes to load and unload. `--cargo` lists what each way brought.
//! `--all-at-once` is the comparison as it was made first (#399): everything stands and
//! runs from three years before the save on, and only the last full year counts.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;

use engine::freight::{load, Freight, Loaded, Party, LEAST_LOADS, WARM_UP_YEARS};
use rt3_kit::companies::{self, Finance, Line};
use rt3_kit::rail::{self, TrainDestination};
use rt3_kit::{buildings, calendar, express};

/// What the cars of the save were paid of what their groups' fares come to: exact for
/// each car of mail and troops, less what the towns' terms had come to by then. The
/// first company is a player's and the others the computer's, who are paid more.
const TERMS: [f64; 2] = [1.047, 1.104];
/// What passengers pay more for the two locomotives of the save, by the table of the
/// version that made it.
const COMFORT: [(&str, f32); 2] = [("Stirling", 1.30), ("Duke", 1.15)];
/// World units a minute for each mile an hour (`train-cargo-v1.md`).
const UNITS_PER_MPH_MINUTE: f64 = 0.003_83;
/// The way of a line to the straight one: the pieces three trains of the save had just
/// run over against the crow's way between those stations.
const DETOUR: f64 = 1.05;
/// Where the ledger has no mean speed.
const USUAL_SPEED: f64 = 20.0;
const LEAST_GAIN: f32 = 1_500.0;
/// Line 37 is a company's miles of track, two pieces each; line 38 its mean speed.
const MILES: usize = 37;
const SPEED: usize = 38;
/// The state of the economy in 1871 to 1878, as the companies' credit and share prices
/// leave it (`money-and-shares-v1.md`), which the save does not keep.
const ECONOMY: [usize; 8] = [2, 3, 4, 4, 3, 2, 1, 1];
const MONTH: f64 = 40_320.0;
const YEAR: f64 = 12.0 * MONTH;

struct Train {
    company: usize,
    stops: Vec<usize>,
    cars: usize,
    comfort: f32,
    /// The stop it is bound for, and the minute it is there.
    next: usize,
    due: f64,
    /// Cargo, loads and dollars.
    aboard: Vec<(usize, f32, f64)>,
    parties: Vec<Party>,
}

/// What stands on the map from when on, in minutes since the start.
struct Station {
    at: [f64; 2],
    size: usize,
    since: f64,
}

/// A car that arrived.
struct Brought {
    seed: u64,
    year: usize,
    company: usize,
    way: (usize, usize),
    cargo: usize,
    loads: f64,
    dollars: f64,
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (options, args): (Vec<_>, Vec<_>) = args.iter().partition(|arg| arg.starts_with("--"));
    let [home, save, rest @ ..] = args.as_slice() else {
        eprintln!("usage: express_railway_against_save <install-root> <save> [seeds] [--cargo] [--all-at-once]");
        return ExitCode::from(2);
    };
    let has = |name: &str| options.iter().any(|one| *one == name);
    let seeds = rest.first().and_then(|s| s.parse().ok()).unwrap_or(5);
    let (cargo, at_once) = (has("--cargo"), has("--all-at-once"));
    match compare(Path::new(home), Path::new(save), seeds, cargo, at_once) {
        Some(()) => ExitCode::SUCCESS,
        None => {
            eprintln!("{save}: a part of it does not read");
            ExitCode::from(1)
        }
    }
}

fn float(bytes: &[u8], at: usize) -> Option<f32> {
    Some(f32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn word(bytes: &[u8], at: usize) -> Option<usize> {
    let word = u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?);
    usize::try_from(word).ok()
}

/// A line of a company's ledger, so many years ago, the statistics too.
fn ledger(company: &[u8], line: usize, ago: usize) -> Option<f64> {
    let at = 0xd7f + (line * companies::LEDGER_YEARS + ago) * 8;
    Some(f64::from_le_bytes(
        company.get(at..at + 8)?.try_into().ok()?,
    ))
}

/// The save as the freight model reads it. The one with a running railway is of an
/// earlier version, 9609, whose parts used here are the same: it is read under the
/// later number.
fn read(save: &Path, bytes: &[u8], home: &Path) -> Result<Loaded, String> {
    const KNOWN: u32 = 9_701;
    if bytes.get(..4) == Some(&KNOWN.to_le_bytes()[..]) {
        return load(save, home).map_err(|e| e.to_string());
    }
    let copy = std::env::temp_dir().join(format!("express-{}.gmp", std::process::id()));
    let mut bytes = bytes.to_vec();
    bytes[..4].copy_from_slice(&KNOWN.to_le_bytes());
    std::fs::write(&copy, bytes).map_err(|e| e.to_string())?;
    let read = load(&copy, home).map_err(|e| e.to_string());
    let _ = std::fs::remove_file(&copy);
    read
}

fn compare(home: &Path, save: &Path, seeds: u64, by_cargo: bool, at_once: bool) -> Option<()> {
    let bytes = std::fs::read(save).ok()?;
    let mut saved = read(save, &bytes, home)
        .map_err(|e| eprintln!("{e}"))
        .ok()?;
    if !saved.missing.is_empty() {
        eprintln!("{:?}", saved.missing);
        return None;
    }
    let last = calendar::read(&bytes)?.current.year as usize;
    let standing = buildings::read(&bytes)?.records;
    let built = |record: &buildings::BuildingRecord| word(&record.data, 0x3d5);
    // The first buildings are as old as the three years before the game.
    let first = standing.iter().filter_map(built).min()? + WARM_UP_YEARS as usize;
    let first = if at_once { last - 3 } else { first };
    // Those put up in a year are spread over it, for the save keeps no month.
    let mut later: Vec<(f64, usize)> = Vec::new();
    let mut of_year: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (index, record) in standing.iter().enumerate() {
        let year = built(record)?;
        if year >= first && !at_once {
            of_year.entry(year).or_default().push(index);
        }
    }
    for (year, all) in &of_year {
        for (place, index) in all.iter().enumerate() {
            let part = (place as f64 + 0.5) / all.len() as f64;
            later.push((((year - first) as f64 + part) * YEAR, *index));
        }
    }
    let placed = saved.map.buildings.clone();
    let mut index = 0;
    saved.map.buildings.retain(|_| {
        index += 1;
        !later.iter().any(|(_, late)| *late == index - 1)
    });

    let mut stations = BTreeMap::new();
    for record in rail::stations(&bytes)?.records {
        let links = rail::station_links(&record)?;
        // A building's own number, which the station names.
        let own = |one: &&buildings::BuildingRecord| {
            word(&one.data, 0x2a4) == Some(links.building_slot as usize)
        };
        let building = standing.iter().find(own)?;
        let at = buildings::POSITION_OFFSET;
        let [x, z] = [at, at + 8].map(|at| float(&building.data, at));
        // The cells it reaches tell its size; one that never had a train's stop is a
        // tower or a shed.
        let size = match word(&record.data, 0x38)? {
            25 => 2,
            9 => 1,
            _ => 0,
        };
        let since = built(building)?.saturating_sub(first) as f64 * YEAR;
        let at = [f64::from(x?) / 92.0, f64::from(z?) / 92.0];
        stations.insert(links.station_slot as usize, Station { at, size, since });
    }

    let companies: Vec<_> = companies::read(&bytes)?.records;
    let mut speeds: BTreeMap<(usize, usize), f64> = BTreeMap::new();
    let mut miles = vec![0.0; last - first];
    for record in &companies {
        let id = Finance::read(record)?.id as usize;
        for year in first..last {
            miles[year - first] += ledger(&record.data, MILES, last - year)?;
            let speed = ledger(&record.data, SPEED, last - year)?;
            speeds.insert((id, year), if speed > 1.0 { speed } else { USUAL_SPEED });
        }
    }

    let collection = rail::trains(&bytes)?;
    let routes = rail::train_routes(&collection)?;
    let consists = rail::train_consists(&collection, &rail::cars(&bytes)?)?
        .iter()
        .map(|cars| String::from_utf8_lossy(cars.first().map_or(&[], |car| car.type_id)).into())
        .collect::<Vec<String>>();
    let trains = || -> Option<Vec<Train>> {
        let mut found = Vec::new();
        for ((record, route), engine) in collection.records.iter().zip(&routes).zip(&consists) {
            let stops = route.destinations.iter().filter_map(|stop| match stop {
                TrainDestination::Station(slot) => Some(usize::from(*slot)),
                TrainDestination::Track(_) => None,
            });
            let company = word(&record.data, 0x51)?;
            let bought = word(&record.data, 0xd4)?;
            // Its upkeep in its first year against the next, which costs 8 % more for its
            // age, tells the part of the year it had.
            let upkeep = |ago: usize| float(&record.data, 0x131 + ago * 4).map(f64::from);
            let part = match (last - bought).checked_sub(1) {
                Some(next) if next > 0 => upkeep(next + 1)? / (upkeep(next)? / 1.0816),
                _ => 0.3,
            };
            let year = bought.saturating_sub(first) as f64;
            let since = year + 1.0 - part.clamp(0.0, 1.0);
            let looks = COMFORT.iter().find(|(name, _)| engine.starts_with(name));
            found.push(Train {
                company,
                stops: stops.collect(),
                cars: if company == 1 { 4 } else { 5 },
                comfort: looks.map_or(1.0, |(_, looks)| *looks),
                next: 0,
                due: if at_once { 0.0 } else { since * YEAR },
                aboard: Vec::new(),
                parties: Vec::new(),
            });
        }
        Some(found)
    };
    println!(
        "{} buildings, {} of them later than the opening, {} stations and sheds, {} trains, from {first} on",
        placed.len(),
        later.len(),
        stations.len(),
        routes.len(),
    );
    // The save has a station's year alone. It opened for the first train bought since
    // that calls there.
    for (slot, station) in &mut stations {
        let calling = trains()?.into_iter().filter(|one| one.stops.contains(slot));
        let bought = calling
            .map(|one| one.due)
            .filter(|due| *due >= station.since);
        let bought = bought.fold(f64::INFINITY, f64::min);
        station.since = if at_once { 0.0 } else { bought };
    }
    let mut log: Vec<Brought> = Vec::new();
    let mut waiting = 0;
    for seed in 1..=seeds {
        let mut map = saved.map.clone();
        map.start_year = first as i32;
        let mut run = Freight::new(map, seed, WARM_UP_YEARS).ok()?;
        run.let_travel(saved.draws.clone(), seed);
        run.warm_up();
        let mut trains = trains()?;
        let mut later = later.iter().peekable();
        let mut open: Vec<usize> = Vec::new();
        let mut told = vec![false; trains.len()];
        let mut year = None;
        let end = (last - first) as f64 * YEAR;
        loop {
            let next = (0..trains.len()).min_by(|a, b| trains[*a].due.total_cmp(&trains[*b].due));
            let Some(which) = next.filter(|train| trains[*train].due < end) else {
                break;
            };
            let now = trains[which].due;
            while let Some((when, index)) = later.next_if(|(when, _)| *when <= now) {
                run.advance_quarters((when / 360.0) as u64);
                run.build(&placed[*index]).ok()?;
            }
            let present = (now / YEAR) as usize;
            if year != Some(present) {
                year = Some(present);
                run.count_track((miles[present] * 2.0) as usize);
                if !at_once {
                    run.set_economy(ECONOMY.get(present).copied().unwrap_or(2));
                }
            }
            run.advance_quarters((now / 360.0) as u64);
            for (slot, station) in &stations {
                let called = trains.iter().any(|one| one.stops.contains(slot));
                if called && station.since <= now && !open.contains(slot) {
                    run.open_stop_of(*slot, station.at, station.size).ok()?;
                    open.push(*slot);
                }
            }
            // A stop that is not built yet is left out of a train's way.
            let train = &mut trains[which];
            let stops: Vec<usize> = train
                .stops
                .iter()
                .copied()
                .filter(|stop| open.contains(stop))
                .collect();
            if stops.len() < 2 {
                train.due += MONTH;
                continue;
            }
            if !std::mem::replace(&mut told[which], stops.len() == train.stops.len()) {
                run.announce(
                    &stops
                        .iter()
                        .map(|stop| (*stop, [true; 3]))
                        .collect::<Vec<_>>(),
                );
            }
            let speed = speeds[&(train.company, first + present)];
            let company = train.company;
            for (way, cargo, loads, dollars) in call(&mut run, train, &stops, &stations, speed) {
                log.push(Brought {
                    seed,
                    year: first + present,
                    company,
                    way,
                    cargo,
                    loads,
                    dollars,
                });
            }
        }
        run.advance_quarters((end / 360.0) as u64);
        let near = |cell| !run.stations_for(cell).is_empty();
        let waits = run.parties().iter();
        waiting += waits.filter(|one| near(one.cell) && near(one.goal)).count();
    }
    let groups = express::read(&bytes)?;
    let held = groups.iter().filter(|one| one.served && one.train == 0);
    println!(
        "groups that wait where a line can take them: {} in the save | {} in the model",
        held.count(),
        waiting as u64 / seeds
    );
    let names: Vec<&str> = saved
        .map
        .cargo
        .iter()
        .map(|one| one.name.as_str())
        .collect();
    let kinds: Vec<usize> = names
        .iter()
        .map(|name| usize::from(!engine::freight::KINDS.contains(name)))
        .collect();
    let counted = if at_once { last - 1 } else { first }..last;
    let years = counted.len() as f64;
    log.retain(|one| counted.contains(&one.year));
    let per_seed = |of: &dyn Fn(&&Brought) -> bool| -> Vec<f64> {
        let sum = |seed| {
            let mine = log.iter().filter(|one| one.seed == seed);
            mine.filter(of)
                .fold(0.0, |sum, one| sum + one.dollars / 1_000.0)
        };
        (1..=seeds).map(sum).collect()
    };
    let range = |sums: Vec<f64>| {
        let least = sums.iter().copied().fold(f64::INFINITY, f64::min);
        let most = sums.iter().copied().fold(0.0, f64::max);
        (sums.iter().sum::<f64>() / seeds as f64, least, most)
    };
    for record in &companies {
        let id = Finance::read(record)?.id as usize;
        for (kind, name) in ["express", "freight"].into_iter().enumerate() {
            println!("company {id}, {name}: the ledger | the model, mean of {seeds} seeds, least and most, $K; loads");
            let line = [Line::ExpressRevenue, Line::FreightRevenue][kind] as usize;
            let of = |one: &&Brought| one.company == id && kinds[one.cargo] == kind;
            let mut booked = 0.0;
            for year in counted.clone() {
                let own = ledger(&record.data, line, last - year)? / 1_000.0;
                booked += own;
                let hauled = ledger(&record.data, 24 + 2 * kind, last - year)?;
                let (mean, least, most) = range(per_seed(&|one| of(one) && one.year == year));
                let loads = log.iter().filter(of).filter(|one| one.year == year);
                let loads = loads.fold(0.0, |sum, one| sum + one.loads) / seeds as f64;
                println!("  {year}  {own:5.0} | {mean:5.0} ({least:.0} to {most:.0}); {hauled:4.1} | {loads:4.1}");
            }
            let (mean, least, most) = range(per_seed(&of));
            println!(
                "  a year {:5.0} | {:5.0} ({:.0} to {:.0})",
                booked / years,
                mean / years,
                least / years,
                most / years
            );
        }
        if !by_cargo {
            continue;
        }
        let mut sums: BTreeMap<((usize, usize), usize), [f64; 2]> = BTreeMap::new();
        for one in log.iter().filter(|one| one.company == id) {
            let sum = sums.entry((one.way, one.cargo)).or_default();
            sum[0] += one.loads;
            sum[1] += one.dollars;
        }
        for (((from, to), cargo), [loads, dollars]) in sums {
            println!(
                "    {from:2} to {to:2}  {:12} {:5.2} loads a year at ${:6.0}",
                names[cargo],
                loads / seeds as f64 / years,
                dollars / loads
            );
        }
    }
    Some(())
}

/// What a car brought: its way, cargo, loads and dollars.
type Car = ((usize, usize), usize, f64, f64);

/// A train is at its next stop: it unloads, loads for the one after it and goes on.
fn call(
    run: &mut Freight,
    train: &mut Train,
    stops: &[usize],
    stations: &BTreeMap<usize, Station>,
    speed: f64,
) -> Vec<Car> {
    let count = stops.len();
    let here = train.next % count;
    let (at, to) = (stops[here], stops[(here + 1) % count]);
    let from = stops[(here + count - 1) % count];
    let mut brought = Vec::new();
    let mut loads = 0.0;
    for (cargo, load, dollars) in train.aboard.drain(..) {
        loads += f64::from(load);
        brought.push(((from, at), cargo, f64::from(load), dollars));
        if run.express_kind(cargo).is_none() {
            run.bring(at, cargo, load);
        }
    }
    let way = |a: usize, b: usize| {
        let ([ax, az], [bx, bz]) = (stations[&a].at, stations[&b].at);
        (ax - bx).hypot(az - bz) * 92.0 * DETOUR / (speed * UNITS_PER_MPH_MINUTE)
    };
    run.alight(at, std::mem::take(&mut train.parties));
    run.learn_way(from, at, [true; 3], way(from, at) as f32);
    run.reckon(at, to, train.cars, u64::MAX);
    let days = way(at, to) / 1_440.0;
    // New stations pay more, as the engine's rule for a town's age has it.
    let age = |stop: usize| match ((train.due - stations[&stop].since) / YEAR) as i32 {
        0..2 => 1.15,
        2 => 1.10,
        3 => 1.05,
        _ => 1.0,
    };
    let terms = TERMS[usize::from(train.company > 1)] * age(at) * age(to);
    while train.aboard.len() < train.cars {
        let mut best = (None, LEAST_GAIN);
        for offer in run.offers(at) {
            let there = run.stop_price(to, offer.cargo).unwrap_or(0);
            let gain = (there - offer.price) as f32 * offer.loads.min(1.0);
            if offer.loads >= LEAST_LOADS && gain > best.1 {
                best = (Some(offer.cargo), gain);
            }
        }
        for cargo in 0..run.map().cargo.len() {
            let Some(kind) = run.express_kind(cargo) else {
                continue;
            };
            let (loads, value) = run.would_board(at, to, kind);
            if loads >= LEAST_LOADS && value > best.1 {
                best = (Some(cargo), value);
            }
        }
        let Some(cargo) = best.0 else {
            break;
        };
        let car = if let Some(kind) = run.express_kind(cargo) {
            let looks = if kind == 0 { train.comfort } else { 1.0 };
            let (value, boarded) = run.board((at, to), kind, 1.0, looks);
            let loads = boarded.len() as f32 / 5.0;
            train.parties.extend(boarded);
            let kept = engine::freight::keeps(kind, run.year()).powf(days);
            (cargo, loads, f64::from(value) * terms * kept)
        } else {
            let there = run.stop_price(to, cargo).unwrap_or(0) as f32;
            let taken = run.take(at, to, cargo, 1.0);
            let gain = (there * taken.loads - taken.worth).max(0.0);
            (cargo, taken.loads, f64::from(gain) * terms)
        };
        train.aboard.push(car);
    }
    // The first car takes 8,064 minutes, each more 3,456; less since 1850.
    let quicker = 1.0 - 0.67 * f64::from((run.year() - 1850).clamp(0, 150)) / 150.0;
    let cars = train.aboard.len() as f64;
    let loading = if cars > 0.0 {
        (8_064.0 + 3_456.0 * (cars - 1.0)) * quicker
    } else {
        0.0
    };
    let unloading = (3.0 + 4.0 * loads) * 1_152.0 * quicker;
    train.due += way(at, to) + loading + unloading;
    train.next = here + 1;
    brought
}
