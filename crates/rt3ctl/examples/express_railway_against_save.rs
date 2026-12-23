//! Runs a railway of the original's over the freight model and sets what its trains
//! bring beside the company's ledger (`docs/evidence/express-v1.md`, *A railway of the
//! original*).
//!
//! `express_railway_against_save <install-root> <save> [seeds]`: the save's buildings,
//! stations and trains with their stops are put on its own map three years before its
//! date. A train takes the time its mean speed in the save gives for the way as the
//! crow flies and a seventh, and what the original takes to load and unload. What the
//! model brings in the last full year is set beside the ledger's.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;

use engine::freight::{load, Freight, Loaded, Party, LEAST_LOADS, WARM_UP_YEARS};
use rt3_kit::companies::{self, Finance, Line};
use rt3_kit::rail::{self, TrainDestination};
use rt3_kit::{buildings, calendar, express};

/// What the cars of the save are paid for a load, of what the prices and distances
/// give: the mean of its level and its towns' terms.
const TERMS: f64 = 1.06;
/// What passengers pay more for the locomotives of the save: 1.15 for some of its trains
/// and 1.3 for others, by the table of the version that made it.
const COMFORT: f32 = 1.22;
/// World units a minute for each mile an hour (`train-cargo-v1.md`).
const UNITS_PER_MPH_MINUTE: f64 = 0.003_83;
/// The way of a line to the straight one.
const DETOUR: f64 = 1.15;
/// A train whose mean speed the save does not hold.
const USUAL_SPEED: f64 = 17.0;
const LEAST_GAIN: f32 = 1_500.0;

struct Train {
    company: usize,
    stops: Vec<usize>,
    cars: usize,
    speed: f64,
    /// The stop it is bound for, and the minute it is there.
    next: usize,
    due: f64,
    /// Cargo, loads and dollars.
    aboard: Vec<(usize, f32, f64)>,
    parties: Vec<Party>,
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [home, save, rest @ ..] = args.as_slice() else {
        eprintln!("usage: express_railway_against_save <install-root> <save> [seeds]");
        return ExitCode::from(2);
    };
    let seeds = rest.first().and_then(|s| s.parse().ok()).unwrap_or(5);
    match compare(Path::new(home), Path::new(save), seeds) {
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

fn compare(home: &Path, save: &Path, seeds: u64) -> Option<()> {
    let bytes = std::fs::read(save).ok()?;
    let saved = read(save, &bytes, home)
        .map_err(|e| eprintln!("{e}"))
        .ok()?;
    let year = i32::from(calendar::read(&bytes)?.current.year);
    let standing = buildings::read(&bytes)?;
    let place = |slot: usize| {
        // A building's own number, which the station names.
        let own = |one: &&buildings::BuildingRecord| word(&one.data, 0x2a4) == Some(slot);
        let record = standing.records.iter().find(own)?;
        let at = buildings::POSITION_OFFSET;
        let [x, z] = [at, at + 8].map(|at| float(&record.data, at));
        Some([f64::from(x?) / 92.0, f64::from(z?) / 92.0])
    };
    let mut stations = BTreeMap::new();
    for record in rail::stations(&bytes)?.records {
        let links = rail::station_links(&record)?;
        // The cells it reaches tell its size; one that never had a train's stop is a
        // tower or a shed.
        let size = match word(&record.data, 0x38)? {
            25 => 2,
            9 => 1,
            _ => 0,
        };
        stations.insert(
            links.station_slot as usize,
            (place(links.building_slot as usize)?, size),
        );
    }
    let collection = rail::trains(&bytes)?;
    let routes = rail::train_routes(&collection)?;
    let consists = collection.records.iter().zip(&routes);
    let trains = || -> Option<Vec<Train>> {
        let mut found = Vec::new();
        for (record, route) in consists.clone() {
            let stops = route.destinations.iter().filter_map(|stop| match stop {
                TrainDestination::Station(slot) => Some(usize::from(*slot)),
                TrainDestination::Track(_) => None,
            });
            let speed = f64::from(float(&record.data, 0x3d)?);
            let company = word(&record.data, 0x51)?;
            found.push(Train {
                company,
                stops: stops.collect(),
                cars: if company == 1 { 4 } else { 5 },
                speed: if speed > 1.0 { speed } else { USUAL_SPEED },
                next: 0,
                due: 0.0,
                aboard: Vec::new(),
                parties: Vec::new(),
            });
        }
        Some(found)
    };
    let track = rail::track(&bytes)?.records.len();
    let groups = express::read(&bytes)?;
    println!(
        "{} buildings, {} stations and sheds, {} trains, {track} pieces of track; {} groups wait where a line can take them",
        saved.map.buildings.len(),
        stations.len(),
        routes.len(),
        groups.iter().filter(|one| one.served && one.train == 0).count()
    );
    // By company: express and freight, loads and dollars, summed over the seeds.
    let mut sums: BTreeMap<usize, [[f64; 2]; 2]> = BTreeMap::new();
    let mut waiting = 0;
    for seed in 1..=seeds {
        let mut map = saved.map.clone();
        map.start_year = year - 3;
        let mut run = Freight::new(map, seed, WARM_UP_YEARS).ok()?;
        run.let_travel(saved.draws.clone(), seed);
        run.count_track(track);
        run.warm_up();
        let mut trains = trains()?;
        let called =
            |slot: usize, trains: &[Train]| trains.iter().any(|one| one.stops.contains(&slot));
        for (slot, (at, size)) in &stations {
            if called(*slot, &trains) {
                run.open_stop_of(*slot, *at, *size).ok()?;
            }
        }
        for train in &trains {
            let stops: Vec<_> = train.stops.iter().map(|stop| (*stop, [true; 3])).collect();
            run.announce(&stops);
        }
        let end = 3.0 * 12.0 * 40_320.0;
        let last_year = 2.0 * 12.0 * 40_320.0;
        while let Some(train) = trains.iter_mut().min_by(|a, b| a.due.total_cmp(&b.due)) {
            if train.due >= end {
                break;
            }
            run.advance_quarters((train.due / 360.0) as u64);
            call(&mut run, train, &stations, last_year, &mut sums);
        }
        run.advance_quarters((end / 360.0) as u64);
        let near = |cell| !run.stations_for(cell).is_empty();
        waiting += run
            .parties()
            .iter()
            .filter(|one| near(one.cell) && near(one.goal))
            .count();
    }
    println!("the model has {} of them", waiting as u64 / seeds);
    println!("company  kind      in the last full year: ledger | model");
    for record in companies::read(&bytes)?.records {
        let finance = Finance::read(&record)?;
        let Some(sums) = sums.get(&(finance.id as usize)) else {
            continue;
        };
        for (kind, (name, line)) in [
            ("express", Line::ExpressRevenue),
            ("freight", Line::FreightRevenue),
        ]
        .into_iter()
        .enumerate()
        {
            let [loads, dollars] = sums[kind].map(|sum| sum / seeds as f64);
            println!(
                "{:7}  {name}  ${:7.0}K | ${:7.0}K for {loads:.0} loads",
                finance.id,
                finance.line(line, 1)? / 1_000.0,
                dollars / 1_000.0
            );
        }
    }
    Some(())
}

/// A train is at its next stop: it unloads, loads for the one after it and goes on.
fn call(
    run: &mut Freight,
    train: &mut Train,
    stations: &BTreeMap<usize, ([f64; 2], usize)>,
    counted: f64,
    sums: &mut BTreeMap<usize, [[f64; 2]; 2]>,
) {
    let count = train.stops.len();
    let (at, to) = (
        train.stops[train.next],
        train.stops[(train.next + 1) % count],
    );
    let from = train.stops[(train.next + count - 1) % count];
    let mut loads = 0.0;
    for (cargo, load, dollars) in train.aboard.drain(..) {
        loads += f64::from(load);
        let kind = usize::from(run.express_kind(cargo).is_none());
        if train.due >= counted {
            let sum = &mut sums.entry(train.company).or_default()[kind];
            sum[0] += f64::from(load);
            sum[1] += dollars;
        }
        if kind == 1 {
            run.bring(at, cargo, load);
        }
    }
    let way = |a: usize, b: usize| {
        let ([ax, az], [bx, bz]) = (stations[&a].0, stations[&b].0);
        (ax - bx).hypot(az - bz) * 92.0 * DETOUR / (train.speed * UNITS_PER_MPH_MINUTE)
    };
    run.alight(at, std::mem::take(&mut train.parties));
    run.learn_way(from, at, [true; 3], way(from, at) as f32);
    run.reckon(at, to, train.cars, u64::MAX);
    let days = way(at, to) / 1_440.0;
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
            let (value, boarded) =
                run.board((at, to), kind, 1.0, if kind == 0 { COMFORT } else { 1.0 });
            let loads = boarded.len() as f32 / 5.0;
            train.parties.extend(boarded);
            let kept = engine::freight::keeps(kind, run.year()).powf(days);
            (cargo, loads, f64::from(value) * TERMS * kept)
        } else {
            let there = run.stop_price(to, cargo).unwrap_or(0) as f32;
            let taken = run.take(at, to, cargo, 1.0);
            let gain = (there * taken.loads - taken.worth).max(0.0);
            (cargo, taken.loads, f64::from(gain) * TERMS)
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
    train.next = (train.next + 1) % count;
}
