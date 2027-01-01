//! The railways that stand on a map as a game begins (`docs/evidence/standing-railways-v1.md`,
//! #420): track, stations, trains and industry with the company that owns each.
//!
//! The merger of two companies names the word each kind of record keeps its owner in
//! (`0x00427e20`): `+0x22e` of a piece of track, `+0x276` of a building, `+0x51` of a train.
//! A station's owner is its building's.

use crate::buildings;
use crate::calendar;
use crate::companies::{self, Finance};
use crate::rail::{self, TrackState, TrainDestination};

/// What a building's record keeps of who owns it, what was paid for it and the year it was
/// put up.
const OWNER_AT: usize = 0x276;
const PAID_AT: usize = 0x27a;
const BUILT_AT: usize = 0x3d5;
/// The same of a train: its company, the year it was bought, and what it has left of
/// oil, water and sand.
const TRAIN_OWNER_AT: usize = 0x51;
const BOUGHT_AT: usize = 0xd4;
const OIL_AT: usize = 0xdc;
const WATER_AT: usize = 0xe0;
const SAND_AT: usize = 0xe4;
const SPEED_AT: usize = 0xcc;
const RUN_AT: usize = 0x39;
/// Its mean speed, to which each month's end adds a tenth (`0x004a8ec0`).
const PACE_AT: usize = 0x18e;
/// Its name, and whether it is famous: the window of a speed record sets that (`0x0051284c`),
/// and each fare is a fifth more by it (`0x004679b6`).
const TRAIN_NAME_AT: usize = 0x69;
const FAMOUS_AT: usize = 0x1a1;
/// Its mean speed since it came to a stop.
const MEAN_AT: usize = 0x199;
/// A company's record of speed.
const RECORD_AT: usize = 0x347;
/// Its priority, 0 for one that the player has stopped; what it is doing, and for how many
/// minutes still.
const PRIORITY_AT: usize = 0xd8;
const DOING_AT: usize = 0xe8;
const MINUTES_AT: usize = 0xec;
/// For how long it stands once it has run out (`0x004b1b2b`).
const STANDS: f64 = 23_040.0;
/// A train's accounts of ten years, this one first: what it brought, its upkeep and its fuel
/// (`0x004a7270`), and what the years before came to of each (`0x004a72b0`).
const TRAIN_YEARS_AT: [usize; 3] = [0x109, 0x131, 0x159];
const TRAIN_BEFORE_AT: [usize; 3] = [0xfd, 0x101, 0x105];
/// The same of a station: the loads that came and left, and what they were paid
/// (`0x0047d7c0` to `0x0047d7f0`).
const STATION_YEARS_AT: [usize; 4] = [0x4c4, 0x4ec, 0x514, 0x53c];
/// How much ran over a piece of track (`0x0048dfe0`).
const PASSED_AT: usize = 0x22a;
/// The years of those accounts.
pub const YEARS: usize = 10;
/// The byte of a station's record that keeps its cargo there.
const UNLOADS_ONLY_AT: usize = 0x5c9;
/// The first of a station's five tables by cargo: the loads asked for, their price, when, the
/// station one was last sent to, and when.
const MEMORIES_AT: usize = 0x3e;
const CARGO_PLACES: usize = 53;
const CAR_CARGO_AT: usize = 0x38c;
const CAR_LOADS_AT: usize = 0x398;
const CAR_VALUE_AT: usize = 0x39c;
const CAR_KEPT_AT: usize = 0x3a0;
const CAR_COST_AT: usize = 0x3a4;

/// Everything that stands on a map and belongs to somebody.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Standing {
    /// The company the map has its player run. `None` where they found one.
    pub player: Option<u32>,
    pub companies: Vec<Owner>,
    pub pieces: Vec<Piece>,
    pub stations: Vec<Station>,
    pub trains: Vec<Train>,
    pub works: Vec<Works>,
}

/// A company of the map.
#[derive(Debug, Clone, PartialEq)]
pub struct Owner {
    pub id: u32,
    pub name: String,
    /// False once it was wound up. What it built still stands.
    pub active: bool,
    /// Its record of speed in miles an hour (`+0x347`).
    pub record: f64,
}

/// A piece of track.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub slot: u32,
    /// The middles of its two edges in world `(x, z)`: of corners 0 and 1, and of 2 and 3.
    pub ends: [[f64; 2]; 2],
    /// The rails' height at each.
    pub heights: [f64; 2],
    pub state: TrackState,
    /// How much ran over it, as the original counts: each month leaves 0.97 of it.
    pub passed: f64,
}

/// A station, a service tower or a maintenance shed.
#[derive(Debug, Clone, PartialEq)]
pub struct Station {
    pub slot: u32,
    /// The slot of its building.
    pub building: u32,
    pub owner: u32,
    pub name: String,
    /// The type of its building.
    pub kind: String,
    pub at: [f64; 2],
    /// The building's rotation about the vertical, in radians.
    pub rotation: f64,
    /// The piece of track its trains stop at.
    pub piece: Option<u32>,
    pub paid: f64,
    pub built: i32,
    /// What it remembers of the cargoes trains asked it for.
    pub memories: Vec<Memory>,
    /// Trains take nothing on there, by the map (`+0x5c9`). It holds only where cargo is made
    /// once, before the game ([`crate::buildings::is_made_once`]).
    pub unloads_only: bool,
    /// The loads that came and left, and what they were paid, in this year and the last.
    pub moved: [[f64; 4]; 2],
}

/// What a station remembers of a cargo (`docs/evidence/train-cargo-v1.md`): five tables of
/// its record, with a place for each cargo from 1 on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Memory {
    /// Its place in the catalogue, from 1.
    pub cargo: i32,
    /// Loads trains could have taken, and what they could have sold for.
    pub draw: f32,
    pub fetch: f32,
    /// The minutes since a train last asked for it.
    pub asked: i64,
    /// The slot of the station a train last took it to, and the minutes since.
    pub sent: Option<(u32, i64)>,
}

/// A train.
#[derive(Debug, Clone, PartialEq)]
pub struct Train {
    pub owner: u32,
    /// The catalogue ids of its vehicles, the locomotive first.
    pub vehicles: Vec<String>,
    pub stops: Vec<Stop>,
    /// The stop it is bound for.
    pub next: Option<usize>,
    pub bought: i32,
    /// What it has left, from 0 to 1.
    pub water: f64,
    pub sand: f64,
    pub oil: f64,
    /// Where its first vehicle is, in terrain cells.
    pub at: Option<[f64; 2]>,
    /// Its speed in miles an hour, 0 for one that stands.
    pub speed: f64,
    /// The pieces of track it has run since its last stop.
    pub run: f64,
    /// What its cars hold, from the locomotive back. An empty car is left out.
    pub goods: Vec<Goods>,
    /// What it brought, its upkeep and its fuel, both less than nothing: this year's and those
    /// before, and the sums of all that are over.
    pub years: [[f64; 3]; YEARS],
    pub before: [f64; 3],
    /// Its mean speed in miles an hour.
    pub pace: f64,
    /// Its name, if a speed record has made it famous. Every train has a name; that of others
    /// is a number.
    pub famous: Option<String>,
    /// Its mean speed in miles an hour since it came to a stop.
    pub mean: f64,
    /// 0 stopped by the player, 1 low, 2 normal, 3 high.
    pub priority: i32,
    pub breakdown: Option<Breakdown>,
}

/// A train that has broken down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Breakdown {
    /// It will not run again.
    pub crash: bool,
    /// The minutes it has still to run out, and then to stand.
    pub runs_out: f64,
    pub stands: f64,
}

/// What a car holds (`docs/evidence/train-cargo-v1.md`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Goods {
    /// Its place in the catalogue, from 1.
    pub cargo: i32,
    pub loads: f32,
    /// What it pays, settled as it was loaded.
    pub value: f32,
    /// The part of that it still pays.
    pub kept: f32,
    /// What it was worth where it was loaded.
    pub cost: f32,
}

/// A stop of a train, and what it is told to take on there.
#[derive(Debug, Clone, PartialEq)]
pub struct Stop {
    /// `None` for a point of the track without a station.
    pub station: Option<u32>,
    pub least_cars: u8,
    pub most_cars: u8,
    pub cargo: Choice,
    /// Whether it leaves with a caboose, and with a dining car.
    pub extras: [bool; 2],
}

/// The cargo a train takes on at a stop (`0x0041e260`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Any,
    Freight,
    Express,
    /// One cargo by its place in the catalogue, from 1.
    One(i32),
    /// A choice for each car, by the numbers of [`Choice::of_number`]: how many there are, and theirs.
    ByCar(u8, [i32; 8]),
}

impl Choice {
    /// What a number says, of a stop or of one of its cars.
    pub fn of_number(number: i32) -> Choice {
        match number {
            900 => Choice::Any,
            901 => Choice::Freight,
            902 => Choice::Express,
            one => Choice::One(one),
        }
    }

    /// The cars that are chosen one by one; none for any other choice.
    pub fn cars(&self) -> Vec<Choice> {
        match self {
            Choice::ByCar(count, cars) => {
                let cars = cars.iter().take(usize::from(*count));
                cars.map(|car| Choice::of_number(*car)).collect()
            }
            _ => Vec::new(),
        }
    }
}

/// A building that belongs to a company and is no station.
#[derive(Debug, Clone, PartialEq)]
pub struct Works {
    pub owner: u32,
    pub kind: String,
    pub at: [f64; 2],
    pub paid: f64,
}

fn word(data: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

fn float(data: &[u8], at: usize) -> Option<f64> {
    let value = f32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?);
    value.is_finite().then_some(f64::from(value))
}

/// A number that is only shown: nothing where the record has none.
fn view(data: &[u8], at: usize) -> f64 {
    float(data, at).unwrap_or(0.0)
}

fn text(bytes: &[u8]) -> String {
    let used = bytes.split(|byte| *byte == 0).next().unwrap_or_default();
    String::from_utf8_lossy(used).into_owned()
}

/// Which of the numbers of `0x004a71d0` a train is at, from the breakdown on: it runs out
/// (17, or 18 before a crash, `0x004ad922`, `0x004adb82`), stands (11, 12), and is gone (13).
fn breakdown(doing: i32, left: f64) -> Option<Breakdown> {
    let left = left.clamp(0.0, STANDS);
    let (crash, runs_out, stands) = match doing {
        17 | 18 => (doing == 18, left, STANDS),
        11 | 12 => (doing == 12, 0.0, left),
        13 => (true, 0.0, 0.0),
        _ => return None,
    };
    Some(Breakdown {
        crash,
        runs_out,
        stands,
    })
}

/// The original leaves the mark of its text field in a name that was typed.
fn famous(train: &[u8]) -> Option<String> {
    let marked = train.get(FAMOUS_AT).is_some_and(|mark| *mark != 0);
    let name = text(train.get(TRAIN_NAME_AT..)?);
    marked.then(|| name.trim_end_matches('|').to_string())
}

/// Reads what stands on a map. `None` where a part of it does not read: a railway is taken
/// whole or not at all.
pub fn read(bytes: &[u8]) -> Option<Standing> {
    crate::formats::meaning(bytes)?;
    let companies = companies::read(bytes)?
        .records
        .iter()
        .map(|record| {
            let finance = Finance::read(record)?;
            Some(Owner {
                id: finance.id,
                name: companies::name(record).unwrap_or_default().to_string(),
                active: finance.active,
                record: view(&record.data, RECORD_AT),
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let player = crate::money::read(bytes)
        .and_then(|start| start.company)
        .map(|(finance, _)| finance.id);
    let track = rail::track(bytes)?;
    let pieces = track.records.iter().map(piece).collect::<Option<_>>()?;

    let standing = buildings::read(bytes)?;
    let markers = buildings::read_markers(bytes, &standing)?;
    let mut is_station = vec![false; standing.records.len()];
    let mut stations = Vec::new();
    let now = calendar::read(bytes).map(|calendar| i64::from(calendar.minutes));
    for record in &rail::stations(bytes)?.records {
        let links = rail::station_links(record)?;
        let index = markers
            .iter()
            .position(|marker| marker.slot == links.building_slot as usize)?;
        is_station[index] = true;
        let (building, marker) = (&standing.records[index].data, &markers[index]);
        stations.push(Station {
            slot: links.station_slot,
            building: links.building_slot,
            owner: u32::try_from(word(building, OWNER_AT)?).unwrap_or(0),
            name: rail::station_name(record).map_or_else(String::new, |n| text(n.name_bytes)),
            kind: text(marker.fields[0]),
            at: [marker.position[0], marker.position[2]].map(f64::from),
            rotation: f64::from(marker.rotation[1]),
            piece: links.track_slot,
            paid: float(building, PAID_AT)?,
            built: word(building, BUILT_AT)?,
            memories: memories(&record.data, now),
            unloads_only: record
                .data
                .get(UNLOADS_ONLY_AT)
                .is_some_and(|one| *one != 0),
            moved: [0, 1].map(|ago| STATION_YEARS_AT.map(|at| view(&record.data, at + 4 * ago))),
        });
    }
    let mut works = Vec::new();
    for (index, (record, marker)) in standing.records.iter().zip(&markers).enumerate() {
        let owner = u32::try_from(word(&record.data, OWNER_AT)?).unwrap_or(0);
        if owner == 0 || is_station[index] {
            continue;
        }
        works.push(Works {
            owner,
            kind: text(marker.fields[0]),
            at: [marker.position[0], marker.position[2]].map(f64::from),
            paid: float(&record.data, PAID_AT)?,
        });
    }
    Some(Standing {
        player,
        companies,
        pieces,
        stations,
        trains: trains(bytes)?,
        works,
    })
}

fn piece(record: &crate::sparse::SparseBlobRecord) -> Option<Piece> {
    let print = rail::track_footprint(record)?;
    let state = rail::track_state(record)?;
    let corners = print.corners.map(|corner| corner.map(f64::from));
    let middle = |a: usize, b: usize| {
        [
            (corners[a][0] + corners[b][0]) / 2.0,
            (corners[a][2] + corners[b][2]) / 2.0,
        ]
    };
    Some(Piece {
        slot: u32::try_from(record.slot).ok()?,
        ends: [middle(0, 1), middle(2, 3)],
        heights: state.rail_height.map(f64::from),
        state,
        passed: view(&record.data, PASSED_AT),
    })
}

fn trains(bytes: &[u8]) -> Option<Vec<Train>> {
    let collection = rail::trains(bytes)?;
    let cars = rail::cars(bytes)?;
    let routes = rail::train_routes(&collection)?;
    let settings = rail::train_stop_settings(&collection)?;
    let consists = rail::train_consists(&collection, &cars)?;
    let mut trains = Vec::new();
    for (index, record) in collection.records.iter().enumerate() {
        let data = record.data.as_slice();
        let stops = routes[index].destinations.iter().zip(&settings[index]);
        trains.push(Train {
            owner: u32::try_from(word(data, TRAIN_OWNER_AT)?).unwrap_or(0),
            vehicles: consists[index]
                .iter()
                .map(|vehicle| text(vehicle.type_id))
                .collect(),
            stops: stops
                .map(|(stop, (least, most, cargo, extras))| Stop {
                    station: match stop {
                        TrainDestination::Station(slot) => Some(u32::from(*slot)),
                        TrainDestination::Track(_) => None,
                    },
                    least_cars: *least,
                    most_cars: *most,
                    cargo: *cargo,
                    extras: *extras,
                })
                .collect(),
            next: routes[index].current_destination,
            bought: word(data, BOUGHT_AT)?,
            water: float(data, WATER_AT)?,
            sand: float(data, SAND_AT)?,
            oil: float(data, OIL_AT)?,
            at: rail::lead_car_position(record, &cars).map(|at| at.map(f64::from)),
            speed: float(data, SPEED_AT)?,
            run: float(data, RUN_AT)?,
            goods: consists[index]
                .iter()
                .filter_map(|vehicle| goods(&cars, vehicle.car_slot))
                .collect(),
            years: std::array::from_fn(|ago| TRAIN_YEARS_AT.map(|at| view(data, at + 4 * ago))),
            before: TRAIN_BEFORE_AT.map(|at| view(data, at)),
            pace: view(data, PACE_AT),
            famous: famous(data),
            mean: view(data, MEAN_AT),
            priority: word(data, PRIORITY_AT)?,
            breakdown: breakdown(word(data, DOING_AT)?, view(data, MINUTES_AT)),
        });
    }
    Some(trains)
}

/// What a station remembers at the minute `now`; nothing where that is not known.
fn memories(station: &[u8], now: Option<i64>) -> Vec<Memory> {
    let Some(now) = now else {
        return Vec::new();
    };
    let one = |cargo: usize| {
        let at = |table: usize| MEMORIES_AT + (table * CARGO_PLACES + cargo) * 4;
        let since = |table| Some(now - i64::from(word(station, at(table))?).min(now));
        let sent = word(station, at(3))?;
        let sent = u32::try_from(sent).ok().filter(|slot| *slot > 0);
        Some(Memory {
            cargo: cargo as i32,
            draw: float(station, at(0))? as f32,
            fetch: float(station, at(1))? as f32,
            asked: since(2)?,
            sent: sent.zip(since(4)),
        })
    };
    (1..CARGO_PLACES)
        .filter_map(one)
        .filter(|one| one.draw > 0.0 || one.sent.is_some())
        .collect()
}

/// What the car of a slot holds, `None` for an empty one.
fn goods(cars: &crate::sparse::SparseBlobCollection, slot: usize) -> Option<Goods> {
    let car = cars.records.iter().find(|car| car.slot == slot)?;
    let part = |at| float(&car.data, at).map(|part| part as f32);
    let goods = Goods {
        cargo: word(&car.data, CAR_CARGO_AT)?,
        loads: part(CAR_LOADS_AT)?,
        value: part(CAR_VALUE_AT)?,
        kept: part(CAR_KEPT_AT)?,
        cost: part(CAR_COST_AT)?,
    };
    (goods.loads > 0.0).then_some(goods)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rail::{TrackLayout, TrackStructure};
    use std::collections::BTreeMap;

    /// What stands on the shipped maps, by map: the player's company, and for each company
    /// its pieces, stations with towers and sheds, and trains.
    #[test]
    fn the_shipped_maps_say_what_stands_on_them() {
        let Ok(home) = std::env::var("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping the railways of the maps");
            return;
        };
        type Row = (u32, usize, usize, usize);
        let known: BTreeMap<&str, (Option<u32>, Vec<Row>)> = BTreeMap::from([
            ("Dutchlantis", (None, vec![(2, 22, 0, 0), (3, 28, 0, 0)])),
            (
                "East Coast, USA",
                (None, vec![(1, 312, 4, 2), (2, 243, 4, 2)]),
            ),
            ("Eastern Canada", (Some(1), vec![(1, 36, 1, 0)])),
            ("Greenland Growing", (Some(1), vec![(1, 5_626, 54, 1)])),
            (
                "Japan Trembles",
                (Some(2), vec![(1, 237, 6, 2), (2, 1_296, 17, 2)]),
            ),
            ("Poland", (Some(1), vec![(1, 1_666, 14, 3)])),
            ("Rhodes Unfinished", (Some(1), vec![(1, 75, 1, 0)])),
            (
                "Southern Pacific",
                (
                    Some(1),
                    vec![
                        (1, 5, 1, 0),
                        (2, 640, 11, 0),
                        (3, 431, 7, 0),
                        (4, 223, 6, 0),
                        (5, 411, 7, 0),
                        (6, 345, 6, 0),
                    ],
                ),
            ),
            (
                "War Effort",
                (Some(3), vec![(3, 6_269, 63, 2), (4, 0, 0, 3)]),
            ),
        ]);
        let mut seen = 0;
        for entry in std::fs::read_dir(std::path::Path::new(&home).join("maps")).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().and_then(|e| e.to_str()) != Some("gmp") {
                continue;
            }
            let name = path.file_stem().unwrap().to_string_lossy().into_owned();
            let standing = read(&std::fs::read(&path).unwrap()).expect("it reads");
            assert!(standing.works.is_empty(), "{name}: nobody owns industry");
            let rows: Vec<Row> = standing
                .companies
                .iter()
                .map(|one| {
                    let own = |owner: u32| owner == one.id;
                    let pieces = standing.pieces.iter();
                    (
                        one.id,
                        pieces.filter(|p| own(p.state.owner.into())).count(),
                        standing.stations.iter().filter(|s| own(s.owner)).count(),
                        standing.trains.iter().filter(|t| own(t.owner)).count(),
                    )
                })
                .filter(|row| (row.1, row.2, row.3) != (0, 0, 0))
                .collect();
            match known.get(name.as_str()) {
                Some((player, expected)) => {
                    assert_eq!((&standing.player, &rows), (player, expected), "{name}");
                    seen += 1;
                }
                None => assert!(rows.is_empty(), "{name}: {rows:?}"),
            }
        }
        assert_eq!(seen, known.len());
    }

    /// Every link of every piece leads to one that shares its edge, within half a unit.
    #[test]
    fn linked_pieces_share_an_edge() {
        let Ok(home) = std::env::var("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping the joints of the maps' track");
            return;
        };
        for map in [
            "Japan Trembles",
            "Poland",
            "War Effort",
            "Greenland Growing",
        ] {
            let path = std::path::Path::new(&home).join(format!("maps/{map}.gmp"));
            let standing = read(&std::fs::read(path).unwrap()).unwrap();
            let by_slot: BTreeMap<u32, &Piece> =
                standing.pieces.iter().map(|p| (p.slot, p)).collect();
            let mut worst: f64 = 0.0;
            for piece in &standing.pieces {
                let links = piece.state.neighbors.iter().chain([&piece.state.branch]);
                for other in links.flatten() {
                    let other = by_slot[other];
                    let apart = piece.ends.iter().flat_map(|a| {
                        let far = |b: &[f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
                        other.ends.iter().map(far).collect::<Vec<_>>()
                    });
                    worst = worst.max(apart.fold(f64::INFINITY, f64::min));
                }
            }
            assert!(worst < 0.5, "{map}: {worst}");
        }
    }

    #[test]
    fn japans_player_takes_over_a_railway_of_every_kind() {
        let Ok(home) = std::env::var("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping Japan's railway");
            return;
        };
        let path = std::path::Path::new(&home).join("maps/Japan Trembles.gmp");
        let standing = read(&std::fs::read(path).unwrap()).unwrap();
        let own: Vec<&Piece> = standing
            .pieces
            .iter()
            .filter(|piece| piece.state.owner == 2)
            .collect();
        assert!(own.iter().all(|piece| piece.state.electric));
        let double = |piece: &&&Piece| piece.state.layout == TrackLayout::Double;
        assert_eq!(own.iter().filter(double).count(), 138);
        let tunnels = own
            .iter()
            .filter(|piece| matches!(piece.state.structure, TrackStructure::Tunnel { .. }));
        assert_eq!(tunnels.count(), 155);
        let trains: Vec<&Train> = standing.trains.iter().filter(|t| t.owner == 2).collect();
        assert_eq!(trains[0].vehicles, ["EF66L"]);
        let stops: Vec<Option<u32>> = trains[0].stops.iter().map(|stop| stop.station).collect();
        assert_eq!(stops, [Some(8), Some(11)]);
        let stop = &trains[0].stops[0];
        assert_eq!((stop.least_cars, stop.most_cars), (0, 4));
        assert_eq!(trains[0].stops[0].cargo, Choice::Any);
        let tokyo = standing.stations.iter().find(|one| one.slot == 8).unwrap();
        assert_eq!((tokyo.name.as_str(), tokyo.paid), ("Tokyo", 200_000.0));
        assert_eq!(tokyo.kind, "KyotoStationLrg");
    }
}
