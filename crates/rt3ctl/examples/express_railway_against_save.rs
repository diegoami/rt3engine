//! Runs a railway of the original's over the freight model and sets what its trains
//! bring beside the companies' ledgers, year by year (`docs/evidence/express-v1.md`,
//! *A railway of the original*).
//!
//! `express_railway_against_save <install-root> <save> [seeds] [--cargo]
//! [--all-at-once]`: the save's buildings, stations and trains are put on its own map
//! when the save says they were built or bought, from the game's first year on. A train
//! goes from stop to stop at its company's mean speed of the year, and takes what the
//! original takes to load and unload. `--cargo` lists what each way brought.
//! `--moved` lets the trains move by the rules of `engine::pull` over the save's own
//! track, in place of the ledger's mean speeds, and sets speeds, fuel and breakdowns
//! beside the ledger's (`docs/evidence/train-movement-v1.md`).
//! `--all-at-once` is the comparison as it was made first (#399): everything stands and
//! runs from three years before the save on, and only the last full year counts.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;

use engine::freight::{load, Freight, Loaded, Party, LEAST_LOADS, WARM_UP_YEARS};
use engine::pull::{quicker, Haul, Load, Outside, Puller, Slopes, Stock, Under};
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
    /// Its locomotive as the save calls it, what it takes along, and how its last leg
    /// went: the minutes, the mean speed that is counted, and the pieces of track.
    engine: String,
    haul: Haul,
    ran: Option<(f64, f64, f64)>,
}

/// The save's own track under each way between two stations, for trains that move by
/// the rules.
struct Moves {
    stock: Stock,
    /// By station, the piece it stands at.
    at: BTreeMap<usize, u32>,
    pieces: BTreeMap<u32, Piece>,
    ways: std::cell::RefCell<BTreeMap<(usize, usize), std::rc::Rc<Way>>>,
    draws: std::cell::Cell<u64>,
    /// By company and year, over all seeds: fuel, breakdowns, pieces of track run.
    book: std::cell::RefCell<BTreeMap<(usize, i32), [f64; 3]>>,
}

struct Piece {
    at: [f64; 2],
    axis: [f64; 2],
    slope: f64,
    deck: f64,
    beside: Vec<u32>,
    /// A tower for water and sand, or a shed for oil.
    serves: Option<bool>,
}

struct Way {
    slopes: Slopes,
    length: f64,
    /// Where something on the way serves trains, and whether it is a tower.
    serves: Vec<(f64, bool)>,
}

/// The original's pieces are of this length.
const PIECE: f64 = 33.3;
/// The minutes a stop at a tower or a shed takes before and after the filling.
const HALT: f64 = 4_320.0;

impl Moves {
    fn read(bytes: &[u8], home: &Path) -> Option<Moves> {
        let mut pieces = BTreeMap::new();
        for record in rail::track(bytes)?.records {
            let (print, state) = (rail::track_footprint(&record)?, rail::track_state(&record)?);
            let axis = print.axis();
            let rise = f64::from(state.rail_height[1] - state.rail_height[0]);
            use rail::{BridgeKind, TrackStructure::Bridge};
            let deck = match state.structure {
                Bridge(BridgeKind::Steel) => 0.75,
                Bridge(BridgeKind::Suspension) => 0.9,
                Bridge(BridgeKind::Wood) => 0.5,
                _ => 1.0,
            };
            let beside = state.neighbors.into_iter().chain([state.branch]);
            pieces.insert(
                record.slot as u32,
                Piece {
                    at: print.anchor.map(f64::from),
                    axis,
                    slope: (rise / axis[0].hypot(axis[1])).atan(),
                    deck,
                    beside: beside.flatten().collect(),
                    serves: None,
                },
            );
        }
        let mut at = BTreeMap::new();
        for record in rail::stations(bytes)?.records {
            let links = rail::station_links(&record)?;
            if let Some(piece) = links.track_slot {
                at.insert(links.station_slot as usize, piece);
            }
        }
        for one in rail::station_buildings(bytes)? {
            let kind = match String::from_utf8_lossy(one.marker.fields[0]).as_ref() {
                name if name.contains("ServiceTower") => true,
                name if name.contains("Maint") => false,
                _ => continue,
            };
            if let Some(piece) = one.links.track_slot.and_then(|slot| pieces.get_mut(&slot)) {
                piece.serves = Some(kind);
            }
        }
        Some(Moves {
            stock: Stock::read(home).ok()?,
            at,
            pieces,
            ways: Default::default(),
            draws: std::cell::Cell::new(1),
            book: Default::default(),
        })
    }

    fn draw(&self) -> f64 {
        // SplitMix64, as the engine draws.
        self.draws
            .set(self.draws.get().wrapping_add(0x9e37_79b9_7f4a_7c15));
        let mut z = self.draws.get();
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// The shortest way between two stations over the save's pieces.
    fn way(&self, from: usize, to: usize) -> std::rc::Rc<Way> {
        if let Some(way) = self.ways.borrow().get(&(from, to)) {
            return way.clone();
        }
        let (start, end) = (self.at[&from], self.at[&to]);
        let mut came: BTreeMap<u32, u32> = BTreeMap::from([(start, start)]);
        let mut open = std::collections::VecDeque::from([start]);
        while let Some(slot) = open.pop_front() {
            for next in &self.pieces[&slot].beside {
                if self.pieces.contains_key(next) && !came.contains_key(next) {
                    came.insert(*next, slot);
                    open.push_back(*next);
                }
            }
        }
        let mut slots = vec![end];
        while slots[slots.len() - 1] != start {
            slots.push(came[&slots[slots.len() - 1]]);
        }
        slots.reverse();
        let angle = |a: &Piece, b: &Piece| {
            let ([a, b], [c, d]) = (a.axis, b.axis);
            (a * d - b * c).abs().atan2((a * c + b * d).abs())
        };
        let unders = (0..slots.len()).map(|index| {
            let piece = &self.pieces[&slots[index]];
            let before = index
                .checked_sub(1)
                .map(|index| &self.pieces[&slots[index]]);
            let after = slots.get(index + 1).map(|slot| &self.pieces[slot]);
            let (a, b) = (before.unwrap_or(piece).at, after.unwrap_or(piece).at);
            let along = (b[0] - a[0]) * piece.axis[0] + (b[1] - a[1]) * piece.axis[1];
            Under {
                slope: if along >= 0.0 {
                    piece.slope
                } else {
                    -piece.slope
                },
                bend: before
                    .into_iter()
                    .chain(after)
                    .map(|one| angle(piece, one))
                    .sum(),
                deck: piece.deck,
            }
        });
        let serves = slots.iter().enumerate().filter_map(|(index, slot)| {
            Some(((index as f64 + 0.5) * PIECE, self.pieces[slot].serves?))
        });
        let way = std::rc::Rc::new(Way {
            slopes: Slopes::from_pieces(PIECE, unders.collect()),
            length: slots.len() as f64 * PIECE,
            serves: serves.collect(),
        });
        self.ways.borrow_mut().insert((from, to), way.clone());
        way
    }

    /// Runs a train over a leg, from a minute on, and lets it stop at a tower or a shed
    /// where it is low. The minutes, the mean speed as it is counted and the pieces.
    fn leg(
        &self,
        train: &mut Train,
        way: &Way,
        cars: &[f64],
        now: f64,
        year: i32,
    ) -> (f64, f64, f64) {
        const STEP: f64 = 1_344.0;
        const WEEK: f64 = MONTH / 4.0;
        let engine = self
            .stock
            .engines
            .iter()
            .find(|one| one.id.eq_ignore_ascii_case(&train.engine));
        let puller = Puller {
            engine: engine.expect("a locomotive of the installation"),
            age: year - train.haul.bought,
            outside: Outside::of_year(year),
        };
        let load = Load::of(puller.engine, cars.iter().copied(), 28.0);
        train.haul.weight = load.weight();
        train.haul.leaves();
        let (mut at, mut speed, mut time, mut mean) = (0.0, 0.0, 0.0, 0.0);
        let mut passed = 0.0;
        while at < way.length {
            let haul = &mut train.haul;
            let to_week = WEEK - (now + time).rem_euclid(WEEK);
            let step = STEP.min(to_week.max(1.0));
            let low = |tower: bool| {
                if tower {
                    haul.water.min(haul.sand) < 0.6
                } else {
                    haul.oil < 0.6
                }
            };
            let stop = way
                .serves
                .iter()
                .find(|(place, tower)| *place > passed && low(*tower));
            let until = stop.map_or(way.length, |(place, _)| *place);
            haul.nears(until - at, speed);
            let (next, then) = puller.run(&load, &way.slopes, haul, (at, speed), until, step);
            let month = ((now + time) % YEAR / MONTH) as u8 + 1;
            let well = haul.trouble.is_none();
            haul.pass(
                &puller,
                &load,
                &way.slopes,
                (at, next),
                (month, 12, false),
                || self.draw(),
            );
            let mut book = self.book.borrow_mut();
            let own = book.entry((train.company, year)).or_default();
            own[0] += haul.bill(&puller);
            own[1] += f64::from(u8::from(well && haul.trouble.is_some()));
            own[2] += (next - at) / PIECE;
            time += step;
            if haul.trouble.is_some() && haul.suffer(step) {
                haul.trouble = None;
            }
            (at, speed) = (next, then);
            if step == to_week {
                let week = time.min(WEEK);
                mean = (mean * (time - week) + speed * week) / time;
            }
            if let Some((place, tower)) = stop.filter(|(place, _)| at >= *place) {
                (passed, speed) = (*place, 0.0);
                haul.leaves();
                let slow = quicker(year);
                let lacks = if *tower {
                    haul.water.min(haul.sand)
                } else {
                    haul.oil
                };
                let all = if *tower { 14_400.0 } else { 18_720.0 };
                time += 2.0 * HALT + (1.0 - lacks) * all * slow;
                if *tower {
                    (haul.water, haul.sand) = (1.0, 1.0);
                } else {
                    haul.oil = 1.0;
                }
            }
        }
        (time, mean, way.length / PIECE)
    }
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
    /// Half the pieces of the leg, and its mean speed, of a train that moves.
    miles: f64,
    speed: f64,
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (options, args): (Vec<_>, Vec<_>) = args.iter().partition(|arg| arg.starts_with("--"));
    let [home, save, rest @ ..] = args.as_slice() else {
        eprintln!("usage: express_railway_against_save <install-root> <save> [seeds] [--cargo] [--moved] [--all-at-once]");
        return ExitCode::from(2);
    };
    let has = |name: &str| options.iter().any(|one| *one == name);
    let seeds = rest.first().and_then(|s| s.parse().ok()).unwrap_or(5);
    let (cargo, at_once) = (has("--cargo"), has("--all-at-once"));
    let moved = has("--moved");
    match compare(
        Path::new(home),
        Path::new(save),
        seeds,
        (cargo, moved),
        at_once,
    ) {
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

fn compare(
    home: &Path,
    save: &Path,
    seeds: u64,
    (by_cargo, moved): (bool, bool),
    at_once: bool,
) -> Option<()> {
    let bytes = std::fs::read(save).ok()?;
    let moves = moved.then(|| Moves::read(&bytes, home));
    if matches!(moves, Some(None)) {
        eprintln!("the save's track does not read");
        return None;
    }
    let moves = moves.flatten();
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
                engine: engine.clone(),
                haul: Haul::new(bought as i32),
                ran: None,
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
            let (_, sped, pieces) = train.ran.unwrap_or_default();
            let moving = moves.as_ref().map(|moves| (moves, first as i32));
            let brought = call(&mut run, train, &stops, &stations, speed, moving);
            for (way, cargo, loads, dollars) in brought {
                log.push(Brought {
                    seed,
                    year: first + present,
                    company,
                    way,
                    cargo,
                    loads,
                    dollars,
                    miles: loads * pieces / 2.0,
                    speed: sped,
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
        if let Some(moves) = &moves {
            println!("company {id}: mph of all, of express, of freight; fuel $K; breakdowns: the ledger | the model");
            let book = moves.book.borrow();
            let mut sums = [[0.0; 2]; 5];
            for year in counted.clone() {
                let ago = last - year;
                let mine = log
                    .iter()
                    .filter(|one| one.company == id && one.year == year);
                let mean = |kind: Option<usize>| {
                    let of = |one: &&&Brought| kind.is_none_or(|kind| kinds[one.cargo] == kind);
                    let miles: f64 = mine
                        .clone()
                        .filter(|one| of(&one))
                        .map(|one| one.miles)
                        .sum();
                    let sped = mine
                        .clone()
                        .filter(|one| of(&one))
                        .map(|one| one.miles * one.speed);
                    sped.sum::<f64>() / miles.max(1.0)
                };
                let own = book.get(&(id, year as i32)).copied().unwrap_or_default();
                let [fuel, broken, _] = own.map(|sum| sum / seeds as f64);
                let model = [
                    mean(None),
                    mean(Some(0)),
                    mean(Some(1)),
                    fuel / 1_000.0,
                    broken,
                ];
                let mut books = [0.0; 5];
                for (value, line) in books.iter_mut().zip([38, 39, 40, 8, 19]) {
                    *value = ledger(&record.data, line, ago)?;
                }
                books[3] /= -1_000.0;
                print!("  {year} ");
                for (index, (book, model)) in books.into_iter().zip(model).enumerate() {
                    print!(" {book:6.1} | {model:5.1} ");
                    sums[index][0] += book;
                    sums[index][1] += model;
                }
                println!();
            }
            print!("  mean ");
            for [book, model] in sums {
                print!(" {:6.1} | {:5.1} ", book / years, model / years);
            }
            println!();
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
    moving: Option<(&Moves, i32)>,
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
    let took = train
        .ran
        .map_or_else(|| way(from, at), |(minutes, ..)| minutes);
    run.alight(at, std::mem::take(&mut train.parties));
    run.learn_way(from, at, [true; 3], took as f32);
    run.reckon(at, to, train.cars, u64::MAX);
    // What spoils on a leg that is not run yet is taken as on the last.
    let days = train
        .ran
        .map_or_else(|| way(at, to), |(minutes, ..)| minutes)
        / 1_440.0;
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
    let standing = loading + unloading;
    let running = match moving {
        None => way(at, to),
        Some((moves, first)) => {
            let leaves = train.due + standing;
            let year = first + (leaves / YEAR) as i32;
            let cargo = &run.map().cargo;
            let weighs = |car: &(usize, f32, f64)| moves.stock.car(&cargo[car.0].name, year as u32);
            let cars: Vec<f64> = train.aboard.iter().map(weighs).collect();
            let leg = moves.leg(train, &moves.way(at, to), &cars, leaves, year);
            train.ran = Some(leg);
            leg.0
        }
    };
    train.due += running + standing;
    train.next = here + 1;
    brought
}
