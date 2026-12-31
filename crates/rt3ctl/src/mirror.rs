//! The mirror: the bot plays another game that is the truth (#737, `docs/mirror-protocol.md`).
//! A save of it is taken over, the bot goes on for a month on this engine's copy, and what it
//! wants to stand comes out in a player's words. Nothing of the save is written, and the bot is
//! the one that plays every other game.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use engine::money::Deal;
use engine::session::{Session, SessionOrder, StationSize, TimedOrder};
use engine::track::{distance, station_track, Join, WorldPoint};
use rt3_kit::calendar::{self, Date};
use rt3_kit::companies::{Finance, Hauled, Line, LEDGER_YEARS};
use rt3_kit::rail::{TrackLayout, TrackState};
use rt3_kit::standing::Standing;
use serde_json::{json, Map, Value};

use crate::diary;
use crate::durable::refuse_file_in_an_installation;

mod carry;
use crate::player::shunned::{undone, word, Shunned};
use crate::player::{self, mirrored};
use crate::profile::Choice;

/// The version of the protocol.
const VERSION: u32 = 1;
/// The number that the chance of the copy is drawn from: the same save gives the same orders.
const SEED: u64 = 0;
/// The months a copy may run: as long as any game.
const LONG: u32 = 6_000;
/// The minutes of a month, and of a day.
const MONTH: u64 = 40_320;
const DAY: u64 = 1_440;
/// How long what was refused is left alone, in months, and what was too dear.
const A_YEAR: u32 = 12;
const A_WHILE: u32 = 3;
/// So near to the end of a station's own track a line ends at the station, in world units.
const AT_STATION: f64 = 1.0;

/// `rt3ctl mirror next`.
#[derive(Debug, Clone, PartialEq)]
pub struct Next {
    pub path: Option<PathBuf>,
    pub save: PathBuf,
    pub memory: Option<PathBuf>,
    pub answers: Option<PathBuf>,
    /// Kinds of order that the other side cannot do, by their words.
    pub without: Vec<String>,
}

/// `rt3ctl mirror check`.
#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    pub save: PathBuf,
    pub orders: PathBuf,
    pub answers: Option<PathBuf>,
}

/// `rt3ctl mirror list`: what the bot does in the first months from a save, as one list.
#[derive(Debug, Clone, PartialEq)]
pub struct List {
    pub path: Option<PathBuf>,
    pub save: PathBuf,
    pub months: u32,
    pub seed: u64,
}

/// `rt3ctl mirror play`: carries such a list out here, and tells the years.
#[derive(Debug, Clone, PartialEq)]
pub struct Carry {
    pub path: Option<PathBuf>,
    pub save: PathBuf,
    pub orders: PathBuf,
    pub years: u32,
    pub seed: u64,
    /// Where the answers go.
    pub answers: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Next(Next),
    Check(Check),
    List(List),
    Play(Carry),
    /// The years of a save's own company.
    Table(PathBuf),
}

pub fn parse<'a>(args: impl Iterator<Item = &'a String>) -> Result<Command, String> {
    const HOW: &str = "mirror next --save FILE [--memory FILE] [--answers FILE] \
                       [--without KIND,KIND] [--path DIR] | mirror check --save FILE \
                       --orders FILE [--answers FILE] | mirror list --save FILE --months N \
                       [--seed N] [--path DIR] | mirror play --save FILE --orders FILE --years N \
                       [--seed N] [--answers FILE] [--path DIR] | mirror table --save FILE";
    let mut args = args;
    let which = args.next().map_or("", String::as_str);
    let known: &[&str] = match which {
        "next" => &["--save", "--memory", "--answers", "--without", "--path"],
        "check" => &["--save", "--orders", "--answers"],
        "list" => &["--save", "--months", "--seed", "--path"],
        "play" => &[
            "--save",
            "--orders",
            "--years",
            "--seed",
            "--answers",
            "--path",
        ],
        "table" => &["--save"],
        _ => return Err(HOW.to_string()),
    };
    let mut named: BTreeMap<&str, &String> = BTreeMap::new();
    while let Some(name) = args.next() {
        let name = known.iter().find(|one| **one == name.as_str());
        let name = name.ok_or_else(|| HOW.to_string())?;
        let value = args.next().filter(|value| !value.starts_with("--"));
        let value = value.ok_or_else(|| format!("mirror {which}: {name} needs a value"))?;
        if named.insert(name, value).is_some() {
            return Err(format!("mirror {which}: {name} is given twice"));
        }
    }
    let file = |name: &str| named.get(name).map(PathBuf::from);
    let asked = |name: &str| file(name).ok_or_else(|| HOW.to_string());
    let number = |name: &str, none: u64, most: u64| match named.get(name) {
        None => Ok(none),
        Some(text) => (text.parse().ok())
            .filter(|number| *number <= most)
            .ok_or_else(|| format!("mirror {which}: {name} is a number, {most} at the most")),
    };
    let save = asked("--save")?;
    Ok(match which {
        "next" => Command::Next(Next {
            path: file("--path"),
            save,
            memory: file("--memory"),
            answers: file("--answers"),
            without: match named.get("--without") {
                None => Vec::new(),
                Some(kinds) => kinds.split(',').map(str::to_string).collect(),
            },
        }),
        "check" => Command::Check(Check {
            save,
            orders: asked("--orders")?,
            answers: file("--answers"),
        }),
        "list" => Command::List(List {
            path: file("--path"),
            save,
            months: number("--months", 36, 1_200)? as u32,
            seed: number("--seed", SEED, u64::MAX)?,
        }),
        "play" => Command::Play(Carry {
            path: file("--path"),
            save,
            orders: asked("--orders")?,
            years: number("--years", 5, 10)? as u32,
            seed: number("--seed", SEED, u64::MAX)?,
            answers: file("--answers"),
        }),
        _ => Command::Table(save),
    })
}

/// The years of a company that are in its books, one line each, the first first: what it took,
/// what it paid, what it hauled and what it was worth. The running year is the last.
fn years(books: &Finance, year: i32, since: i32) -> String {
    let mut text = String::new();
    for ago in (0..LEDGER_YEARS).rev() {
        let of = year - ago as i32;
        if of < since {
            continue;
        }
        let line = |line: Line| books.line(line, ago).unwrap_or(0.0).round() as i64;
        let hauled = |what: Hauled| {
            let [loads, _] = books.hauled(what, ago).unwrap_or_default();
            (loads * 10.0).round() / 10.0
        };
        let whole = |sum: Option<f64>| sum.unwrap_or(0.0).round() as i64;
        let told = json!({
            "year": of,
            "express": line(Line::ExpressRevenue),
            "freight": line(Line::FreightRevenue),
            "industry": line(Line::IndustryProfits),
            "other": line(Line::MiscRevenue),
            "track_kept": line(Line::TrackMaintenance),
            "stations_kept": line(Line::StationMaintenance),
            "trains_kept": line(Line::TrainMaintenance),
            "fuel": line(Line::Fuel),
            "interest": line(Line::Interest),
            "overhead": line(Line::Overhead),
            "salaries": line(Line::Salaries),
            "other_costs": line(Line::MiscCosts),
            "loads": hauled(Hauled::All),
            "travellers": hauled(Hauled::Express),
            "cash": line(Line::Cash),
            "book_value": whole(books.book_value(ago)),
        });
        text.push_str(&format!("{told}\n"));
    }
    text
}

fn date_json(date: Date) -> Value {
    json!({"year": date.year, "month": date.month, "day": date.day})
}

/// The date of a minute of the game.
fn date_of(minute: u64) -> Value {
    let months = minute / MONTH;
    json!({"year": months / 12, "month": months % 12 + 1, "day": minute % MONTH / DAY + 1})
}

/// A place, to a hundredth of a unit.
fn place(at: WorldPoint) -> Value {
    json!(at.map(|part| (part * 100.0).round() / 100.0))
}

fn places(all: &[WorldPoint]) -> Value {
    all.iter().map(|at| place(*at)).collect()
}

/// The months since the year 0, for what is left alone until a date.
fn months_of(date: &Value) -> Option<u32> {
    let part = |name: &str| date.get(name)?.as_u64();
    u32::try_from(part("year")? * 12 + part("month")?).ok()
}

/// What the bot keeps between two turns: what was refused and until when, and its last orders,
/// which the answers are to.
#[derive(Debug, Default, Clone, PartialEq)]
struct Memory {
    refused: Vec<(Shunned, Option<u32>)>,
    orders: Vec<Value>,
    /// All the bot knows (`player/kept.rs`), and the turn it is of.
    bot: Option<Value>,
}

impl Memory {
    fn read(path: &Path) -> Result<Memory, String> {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Memory::default())
            }
            Err(error) => return Err(format!("{}: {error}", path.display())),
        };
        let broken = || format!("{} is no memory of the mirror", path.display());
        let kept: Value = serde_json::from_slice(&bytes).map_err(|_| broken())?;
        if kept["mirror_memory"] != VERSION {
            return Err(broken());
        }
        let refused = kept["refused"].as_array().ok_or_else(broken)?.iter();
        let refused = refused.map(|one| {
            let until = one["until"].as_u64().map(|until| until as u32);
            Some((shunned_of(one)?, until))
        });
        Ok(Memory {
            refused: refused.collect::<Option<_>>().ok_or_else(broken)?,
            orders: kept["orders"].as_array().ok_or_else(broken)?.clone(),
            bot: Some(kept["bot"].clone()).filter(|bot| !bot.is_null()),
        })
    }

    fn write(&self, path: &Path) -> Result<(), String> {
        let refused = self.refused.iter().map(|(one, until)| {
            let mut kept = match one {
                Shunned::Place(at) => json!({"place": at}),
                Shunned::Line(ends) => json!({"line": ends}),
                Shunned::Industry(at) => json!({"industry": at}),
                Shunned::Kind(kind) => json!({"kind": kind}),
            };
            kept["until"] = json!(until);
            kept
        });
        let kept = json!({
            "mirror_memory": VERSION,
            "refused": refused.collect::<Vec<_>>(),
            "orders": self.orders,
            "bot": self.bot,
        });
        let text = format!("{kept}\n");
        std::fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))
    }

    /// Learns from the answers to its last orders.
    fn learn(&mut self, answers: &[Value]) {
        for answer in answers {
            let refused = matches!(answer["answer"].as_str(), Some("refused" | "part"));
            let order = self.orders.iter();
            let mut order = order.filter(|one| one["order"] == answer["order"]);
            let (true, Some(order)) = (refused, order.next()) else {
                continue;
            };
            let why = answer["why"].as_str().unwrap_or("other");
            let kind = order["do"].as_str().unwrap_or_default().to_string();
            let shunned = match (why, kind.as_str()) {
                // The other side cannot do it at all.
                ("adapter", _) => Shunned::Kind(kind),
                (_, "build-station") => match point(&order["station"]["at"]) {
                    Some(at) => Shunned::Place(at),
                    None => continue,
                },
                (_, "lay-track") => match towns_of(order) {
                    Some(ends) => Shunned::Line(ends),
                    None => continue,
                },
                (_, "build-industry") => match point(&order["at"]) {
                    Some(at) => Shunned::Place(at),
                    None => continue,
                },
                (_, "buy-industry" | "sell-industry") => match point(&order["industry"]["at"]) {
                    Some(at) => Shunned::Industry(at),
                    None => continue,
                },
                // What stands on the line or runs over it is asked for where it is needed,
                // and that may be another time.
                (_, "buy-train" | "send-train" | "train-takes") => continue,
                _ => Shunned::Kind(kind),
            };
            let long = match why {
                "adapter" => None,
                "money" => Some(A_WHILE),
                _ => Some(A_YEAR),
            };
            let from = months_of(&order["date"]).unwrap_or(0);
            let until = long.map(|months| from + months);
            self.refused.retain(|(one, _)| *one != shunned);
            self.refused.push((shunned, until));
        }
    }
}

fn point(value: &Value) -> Option<WorldPoint> {
    let [x, z] = value.as_array()?.as_slice() else {
        return None;
    };
    Some([x.as_f64()?, z.as_f64()?])
}

fn towns_of(order: &Value) -> Option<[String; 2]> {
    let [a, b] = order["towns"].as_array()?.as_slice() else {
        return None;
    };
    Some([a.as_str()?.to_string(), b.as_str()?.to_string()])
}

fn shunned_of(one: &Value) -> Option<Shunned> {
    if let Some(at) = point(&one["place"]) {
        return Some(Shunned::Place(at));
    }
    if let Some(at) = point(&one["industry"]) {
        return Some(Shunned::Industry(at));
    }
    if let Some(kind) = one["kind"].as_str() {
        return Some(Shunned::Kind(kind.to_string()));
    }
    towns_of(&json!({"towns": one["line"]})).map(Shunned::Line)
}

/// The lines of a file of the protocol.
fn lines(path: &Path) -> Result<Vec<Value>, String> {
    let text = std::fs::read_to_string(path);
    let text = text.map_err(|error| format!("{}: {error}", path.display()))?;
    let lines = text.lines().enumerate();
    let lines = lines.filter(|(_, line)| !line.trim().is_empty());
    let read = lines.map(|(index, line)| {
        serde_json::from_str(line)
            .map_err(|error| format!("{}, line {}: {error}", path.display(), index + 1))
    });
    read.collect()
}

/// A station as the other game finds it.
fn station(session: &Session, id: usize) -> Option<Value> {
    let one = session.any_station(id)?;
    let name = one.label.trim_end_matches(" Station");
    let stop = station_track(one.at, one.heading)[1];
    Some(json!({"at": place(one.at), "stop": place(stop), "name": name}))
}

fn size_name(size: StationSize) -> &'static str {
    size.name()
}

/// Turns the orders of a game into those of the protocol, one after another.
struct Teller {
    /// The game as it was before the order that is told.
    session: Session,
    told: Vec<Map<String, Value>>,
    /// The orders of this turn that built each station, and each path of track, bought each
    /// train and built each industry.
    stations: BTreeMap<usize, usize>,
    paths: BTreeMap<usize, usize>,
    trains: BTreeMap<usize, usize>,
    works: BTreeMap<usize, usize>,
    /// The houses that went for what is built next.
    room: Vec<usize>,
    /// The game's minute at the save.
    began: u64,
}

impl Teller {
    fn minute(&self) -> u64 {
        self.session.calendar_minute().unwrap_or(self.began)
    }

    /// How a line's end joins what is there, and the station it is at.
    fn end(&self, at: WorldPoint, join: Option<&Join>) -> (Value, Option<usize>) {
        let Some(join) = join else {
            return (json!("free"), None);
        };
        if let Join::Another { company } = join {
            let of = self.company(*company);
            return (json!({"track_of": of, "at": place(at)}), None);
        }
        let ends_here = |one: &&engine::session::BuiltStation| {
            let [a, _, b] = station_track(one.at, one.heading);
            distance(a, at) < AT_STATION || distance(b, at) < AT_STATION
        };
        let own = match join {
            Join::Station { station, .. } => Some(*station),
            _ => {
                let all = self.session.built_stations().iter();
                all.clone().find(ends_here).map(|one| one.id)
            }
        };
        match own.and_then(|id| Some((station(&self.session, id)?, id))) {
            Some((named, id)) => (json!({"station": named}), Some(id)),
            None => (json!({"track": place(at)}), None),
        }
    }

    fn company(&self, id: u32) -> Value {
        let rivals = self.session.rivals();
        let name = rivals.iter().find(|one| one.id == id).map(|one| one.name);
        json!({"id": id, "name": name})
    }

    fn train(&self, id: usize) -> Value {
        if let Some(order) = self.trains.get(&id) {
            return json!({"made_by": order});
        }
        let trains = self.session.trains();
        let place_of = trains.iter().position(|one| one.id == id);
        let Some(one) = place_of.map(|index| &trains[index]) else {
            return json!({});
        };
        let at = one.drawn.map(|train| {
            let [x, z, _] = train.movement.position().1;
            place([x, z])
        });
        let stops = one.route.map(|(_, schedule)| {
            let stops = schedule.stops.iter();
            let names = stops.filter_map(|stop| {
                let one = self.session.any_station(stop.station.slot)?;
                Some(one.label.trim_end_matches(" Station").to_string())
            });
            names.collect::<Vec<_>>()
        });
        json!({
            "number": place_of.map(|index| index + 1),
            "locomotive": one.consist.locomotive,
            "at": at,
            "stops": stops,
        })
    }

    fn industry(&self, works: usize) -> Value {
        let Some(one) = self.session.industry(works) else {
            return json!({});
        };
        let mut named = json!({"at": place(one.at), "kind": one.label, "file": one.kind});
        if let Some(order) = self.works.get(&works) {
            named["made_by"] = json!(order);
        }
        named
    }

    /// The lines that reach a station and were laid in this turn.
    fn lines_to(&self, stations: &[usize]) -> Vec<usize> {
        let built = stations.iter().filter_map(|id| self.stations.get(id));
        let mut needs: Vec<usize> = built.copied().collect();
        needs.extend(self.paths.values());
        needs
    }

    /// Tells one order and carries it out. `stays` is false for what is taken back later, which
    /// is not told.
    fn tell(
        &mut self,
        order: &SessionOrder,
        stays: bool,
        why: Option<String>,
    ) -> Result<(), String> {
        let before = self.session.clone();
        let number = self.told.len() + 1;
        let mut has = Map::new();
        let mut needs: Vec<usize> = Vec::new();
        let mut merged = false;
        {
            let mut set = |name: &str, value: Value| {
                has.insert(name.to_string(), value);
            };
            match order {
                SessionOrder::BuildTrackPath(path) | SessionOrder::LayTrack { path, .. } => {
                    let laying = match order {
                        SessionOrder::LayTrack { laying, .. } => *laying,
                        _ => Default::default(),
                    };
                    let last = path.points.len().saturating_sub(1);
                    let at = [0, last].map(|index| path.points[index]);
                    let ends = [0, 1].map(|end| self.end(at[end], path.joins[end].as_ref()));
                    let town = |id: usize| {
                        let one = self.session.any_station(id)?;
                        Some(
                            one.serves
                                .first()
                                .cloned()
                                .unwrap_or_else(|| one.label.clone()),
                        )
                    };
                    if let [Some(a), Some(b)] = [0, 1].map(|end| ends[end].1.and_then(town)) {
                        set("towns", json!([a, b]));
                    }
                    set("points", places(&path.points));
                    set("ends", ends.iter().map(|(end, _)| end.clone()).collect());
                    set("double", json!(laying.double));
                    set("electric", json!(laying.electric));
                    set("bridge", json!(laying.bridge.name()));
                    set("tunnels", json!(laying.tunnels.name()));
                    set("overpasses", json!(laying.overpasses));
                    let at: Vec<usize> = ends.iter().filter_map(|(_, id)| *id).collect();
                    needs.extend(at.iter().filter_map(|id| self.stations.get(id)));
                    for join in path.joins.iter().flatten() {
                        if let Join::CommittedEnd { path, .. } | Join::Branch { path } = join {
                            needs.extend(self.paths.get(path));
                        }
                    }
                }
                SessionOrder::DoubleTrack { stretches }
                | SessionOrder::Electrify { stretches }
                | SessionOrder::TakeDownTrack { stretches } => {
                    let pieces = self.session.pieces();
                    let along = stretches.iter().map(|one| places(&pieces.line(*one)));
                    set("stretches", along.collect());
                    let new = stretches.iter().filter_map(|one| self.paths.get(&one.path));
                    needs.extend(new);
                }
                SessionOrder::BuildService {
                    serves, path, at, ..
                } => {
                    set("what", json!(serves.name()));
                    set("on_track", place(*at));
                    needs.extend(self.paths.get(path));
                }
                SessionOrder::TakeDownBuilding { building } => {
                    let ground = self.session.building_ground(*building);
                    if let Some((kind, corners)) = ground {
                        let count = corners.len().max(1) as f64;
                        let middle =
                            |axis: usize| corners.iter().map(|at| at[axis]).sum::<f64>() / count;
                        let at = place([middle(0), middle(1)]);
                        set("building", json!({"at": at, "kind": kind}));
                    }
                }
                SessionOrder::BuyTrain { locomotive, cars } => {
                    let sold = self.session.on_sale().unwrap_or_default();
                    let title = sold.iter().find(|one| one.name == *locomotive);
                    let title = title.map_or(locomotive.as_str(), |one| one.title.trim());
                    set("locomotive", json!({"name": title, "file": locomotive}));
                    set("cars", json!(cars.len()));
                    set("stops", json!([]));
                }
                SessionOrder::AssignSchedule { train, stops, .. } => {
                    let names: Vec<Value> = stops
                        .iter()
                        .filter_map(|id| station(&self.session, *id))
                        .collect();
                    let lines = self.lines_to(stops);
                    // It is one thing to buy a train and to say where it goes.
                    let bought = self.trains.get(train).map(|order| order - 1);
                    match bought.and_then(|index| self.told.get_mut(index)) {
                        Some(told) if stays => {
                            told.insert("stops".into(), json!(names));
                            told.insert("needs".into(), json!(sorted(lines)));
                            merged = true;
                        }
                        _ => {
                            set("train", self.train(*train));
                            set("stops", json!(names));
                            needs.extend(lines);
                        }
                    }
                }
                SessionOrder::ChooseCargo {
                    train,
                    station: id,
                    cargo,
                } => {
                    use engine::carriage::{CarChoice, CargoChoice};
                    let takes = match cargo {
                        CargoChoice::AsItComes => json!("any"),
                        CargoChoice::Goods => json!("goods"),
                        CargoChoice::Express => json!("express"),
                        CargoChoice::Named(names) => json!(names),
                        // The bot gives no such order; a list that has one says it plainly.
                        CargoChoice::Cars(cars) => {
                            let car = |car: &CarChoice| match car {
                                CarChoice::Any => json!("any"),
                                CarChoice::Goods => json!("goods"),
                                CarChoice::Express => json!("express"),
                                CarChoice::One(name) => json!([name]),
                            };
                            json!({ "cars": cars.iter().map(car).collect::<Vec<_>>() })
                        }
                    };
                    set("train", self.train(*train));
                    set("takes", takes);
                    if let Some(named) = id.and_then(|id| station(&self.session, id)) {
                        set("station", named);
                    }
                    needs.extend(self.trains.get(train));
                }
                SessionOrder::RetireTrain { train } => set("train", self.train(*train)),
                SessionOrder::TakeDownStation { station: id } => {
                    if let Some(named) = station(&self.session, *id) {
                        set("station", named);
                    }
                }
                SessionOrder::TakeDownService { building } => {
                    let own = self.session.own_standing();
                    if let Some(one) = own.and_then(|own| own.buildings.get(*building)) {
                        set("building", json!({"at": place(one.at), "kind": one.name}));
                    }
                }
                SessionOrder::BuyIndustry { works } | SessionOrder::SellIndustry { works } => {
                    set("industry", self.industry(*works));
                    needs.extend(self.works.get(works));
                }
                SessionOrder::BuildIndustry { kind, at, heading } => {
                    let types = self.session.industries_to_build();
                    let label = types.iter().find(|one| one.name == *kind);
                    set("kind", json!(label.map_or(kind.as_str(), |one| &one.label)));
                    set("file", json!(kind));
                    set("at", place(*at));
                    set("heading", json!(heading));
                }
                SessionOrder::BuyAccess { territory } => {
                    let all = self.session.territories();
                    let name = all.and_then(|all| all.get(*territory)).map(|one| &one.name);
                    set("territory", json!({"id": territory, "name": name}));
                }
                SessionOrder::Deal(deal) => match deal {
                    Deal::RepayBond(index) => {
                        let books = self.session.books();
                        let bond = books.and_then(|books| books.bonds.get(*index).cloned());
                        if let Some(bond) = bond {
                            let rate = (f64::from(bond.rate) * 1_000.0).round() / 10.0;
                            set("bond", json!({"rate": rate, "due": bond.due_year}));
                        }
                    }
                    Deal::SetDividend(cents) => set("cents", json!(cents)),
                    Deal::BuyShares(shares) | Deal::SellShares(shares) => {
                        set("shares", json!(shares));
                        set("of", json!("own"));
                    }
                    Deal::BuySharesOf { company, shares }
                    | Deal::SellSharesOf { company, shares } => {
                        set("shares", json!(shares));
                        set("of", self.company(*company));
                    }
                    Deal::OfferMerger { company, price } => {
                        set("company", self.company(*company));
                        set("price", json!(price));
                    }
                    _ => {}
                },
                _ => {}
            }
        }
        let known = self.session.built_stations().last().map(|one| one.id);
        let paths = self.session.network().paths().len();
        self.session
            .apply(order.clone())
            .map_err(|refusal| format!("an order of the bot's own was refused: {refusal:?}"))?;
        if !stays || merged {
            return Ok(());
        }
        // A question of the scenario is answered on the other side, and undoing is not told.
        let Some(what) = word(order) else {
            return match order {
                SessionOrder::RemoveLastBuild
                | SessionOrder::AnswerChoice { .. }
                | SessionOrder::SetHorizon { .. } => Ok(()),
                _ => Err(format!(
                    "the protocol has no word for {}",
                    order.canonical()
                )),
            };
        };
        match order {
            SessionOrder::BuildTracksideStation { size, .. }
            | SessionOrder::BuildStationOnTrack { size, .. } => {
                let built = self.session.built_stations().last();
                let built = built.filter(|one| Some(one.id) != known);
                if let Some(one) = built.cloned() {
                    has.insert("station".into(), station(&self.session, one.id).into());
                    has.insert("heading".into(), json!(one.heading));
                    has.insert("size".into(), json!(size_name(*size)));
                    match order {
                        SessionOrder::BuildStationOnTrack { path, at, .. } => {
                            has.insert("on_track".into(), place(*at));
                            has.insert("side".into(), place(one.at));
                            needs.extend(self.paths.get(path));
                        }
                        _ => {
                            let track = station_track(one.at, one.heading);
                            has.insert("track".into(), places(&track));
                        }
                    }
                    self.stations.insert(one.id, number);
                }
            }
            SessionOrder::BuildService {
                serves,
                path,
                at,
                flipped,
            } => {
                let checked = before.check_service(*serves, (*path, *at), *flipped);
                if let Ok((side, _)) = checked {
                    has.insert("side".into(), place(side));
                }
            }
            SessionOrder::BuyTrain { .. } => {
                let new = self.session.trains().iter().map(|one| one.id).max();
                self.trains.extend(new.map(|id| (id, number)));
            }
            SessionOrder::BuildIndustry { .. } => {
                let new = self.session.built_industries().last().map(|one| one.works);
                self.works.extend(new.map(|works| (works, number)));
            }
            _ => {}
        }
        for path in paths..self.session.network().paths().len() {
            self.paths.insert(path, number);
        }
        match order {
            SessionOrder::TakeDownBuilding { .. } => self.room.push(number),
            SessionOrder::BuildTracksideStation { .. }
            | SessionOrder::BuildTrackPath(_)
            | SessionOrder::LayTrack { .. } => needs.append(&mut self.room),
            _ => {}
        }
        // The player's own money pays for their own shares.
        let own = matches!(what, "buy-shares" | "sell-shares");
        let cash = |session: &Session| match own {
            true => session.purse().map_or(0.0, |purse| purse.cash as f64),
            false => session.player().cash,
        };
        let cost = (cash(&before) - cash(&self.session)).round() as i64;
        has.insert("order".into(), json!(number));
        has.insert("do".into(), json!(what));
        has.insert("date".into(), date_of(self.minute()));
        has.insert("needs".into(), json!(sorted(needs)));
        has.insert("cost".into(), json!(cost));
        has.insert("why".into(), json!(why.unwrap_or_default()));
        self.told.push(has);
        Ok(())
    }
}

fn sorted(mut needs: Vec<usize>) -> Vec<usize> {
    needs.sort_unstable();
    needs.dedup();
    needs
}

/// The text of the orders of the next months, and what the bot remembers after them.
fn think(command: &Next, choice: &Choice, memory: &mut Memory) -> Result<String, String> {
    let bytes = std::fs::read(&command.save)
        .map_err(|error| format!("{}: {error}", command.save.display()))?;
    let heading = rt3_kit::save::heading(&bytes).ok_or("the save's heading does not read")?;
    let map = heading.source_map.trim_end_matches(".gmp").to_string();
    let now = calendar::read(&bytes).ok_or("the save's date does not read")?;
    let path = command.path.as_deref();
    let saved = crate::session_cmd::saved_session(choice, path, &command.save, LONG, SEED);
    let (start, rules) = saved?;
    if start.outcome() != engine::session::Outcome::Pending {
        return Err("the game is over in this save".to_string());
    }
    let month = u32::from(now.current.year) * 12 + u32::from(now.current.month);
    let holds = |until: &Option<u32>| until.is_none_or(|until| month < until);
    memory.refused.retain(|(_, until)| holds(until));
    let without = command.without.iter().cloned().map(Shunned::Kind);
    let refused = memory.refused.iter().map(|(one, _)| one.clone());
    let shunned = refused.chain(without).collect();
    // The game goes on to the last day of a month: of this one, or of the next where it is
    // nearly over.
    let day = u64::from(now.minutes) % MONTH / DAY;
    let months = if day < 14 { 1 } else { 2 };
    let until = (u64::from(now.minutes) / MONTH + months) * MONTH - DAY;
    let played = mirrored::turn(start.clone(), memory.bot.as_ref(), shunned);
    let mut played = played.ok_or("the memory is of another game, or of another bot")?;
    let cash = start.player().cash.round() as i64;
    let known = start.orders().len();
    let given = played.session.orders()[known..].to_vec();
    let copy = &mut played.session;
    let minute = copy.calendar_minute().unwrap_or(until);
    let ticks = u64::from(copy.rules().ticks_per_month);
    mirrored::run_on(copy, until.saturating_sub(minute) * ticks / MONTH);
    let copy = &played.session;
    let expects = json!({
        "cash": copy.player().cash.round() as i64,
        "stations": copy.built_stations().len(),
        "trains": copy.trains().len(),
        "industries": copy.industries_owned(),
    });
    let told = translate(start, &given, &played.decisions, u64::from(now.minutes))?;
    let company = rt3_kit::standing::read(&bytes).and_then(|standing| {
        let id = standing.player?;
        let own = standing.companies.iter().find(|one| one.id == id)?;
        Some(json!({"id": id, "name": own.name}))
    });
    let first = json!({
        "mirror": VERSION,
        "map": map,
        "rules": rules,
        "save_sha256": hex(&rt3_kit::save::sha256(&bytes)),
        "bot": player::BOT_VERSION,
        "company": company,
        "date": date_json(now.current),
        "until": date_of(until),
        "cash": cash,
        "orders": told.len(),
        "expects": expects,
    });
    memory.orders = told;
    memory.bot = Some(played.kept);
    let all = std::iter::once(&first).chain(&memory.orders);
    Ok(all.map(|line| format!("{line}\n")).collect())
}

/// The orders of a game that went on from `start` in the protocol's words, as far as they stand.
fn translate(
    start: Session,
    orders: &[TimedOrder],
    decisions: &[Value],
    began: u64,
) -> Result<Vec<Value>, String> {
    let known = start.orders().len();
    let written = diary::entries(decisions);
    let stays = undone(orders);
    let mut teller = Teller {
        session: start,
        told: Vec::new(),
        stations: BTreeMap::new(),
        paths: BTreeMap::new(),
        trains: BTreeMap::new(),
        works: BTreeMap::new(),
        room: Vec::new(),
        began,
    };
    for (index, one) in orders.iter().enumerate() {
        let tick = teller.session.tick();
        teller.session.step_ticks(one.at_tick.saturating_sub(tick));
        let next = written.iter().position(|entry| entry.after > known + index);
        // The first train of a line is bought after what is said of the line.
        let train = matches!(one.order, SessionOrder::BuyTrain { .. });
        let own = |at: usize| written[at].about.is_none() && written[at].ends.is_some();
        let why = match next {
            Some(at) if !train || own(at) => Some(at),
            _ => next.unwrap_or(written.len()).checked_sub(1),
        };
        let why = why.map(|at| &written[at]);
        let why = why.map(|entry| entry.words.clone());
        teller.tell(&one.order, stays[index], why)?;
    }
    Ok(teller.told.into_iter().map(Value::Object).collect())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// So far from where it was wanted something still stands there, in world units: a cell.
const NEAR: f64 = 92.0;
/// Track that is laid by hand meets a place within two cells.
const TRACK_NEAR: f64 = 2.0 * NEAR;
/// Farther than this it is another thing.
const FAR: f64 = 8.0 * NEAR;

/// What a later save says of the player's railway.
struct After {
    standing: Standing,
    cash: Option<f64>,
    player: u32,
}

impl After {
    fn read(bytes: &[u8]) -> Option<After> {
        let standing = rt3_kit::standing::read(bytes)?;
        let player = standing.player?;
        let company = rt3_kit::money::read(bytes).and_then(|start| start.company);
        Some(After {
            cash: company.map(|(finance, _)| finance.cash()),
            standing,
            player,
        })
    }

    fn pieces(&self) -> impl Iterator<Item = &rt3_kit::standing::Piece> {
        let all = self.standing.pieces.iter();
        all.filter(|one| u32::from(one.state.owner) == self.player)
    }

    fn houses(&self) -> impl Iterator<Item = &rt3_kit::standing::Station> {
        let all = self.standing.stations.iter();
        all.filter(|one| one.owner == self.player)
    }

    /// Whether a building of the player's is a station, and not a tower or a shed.
    fn is_station(one: &rt3_kit::standing::Station) -> bool {
        !matches!(one.kind.as_str(), "ServiceTower" | "Maintenance")
    }

    /// Whether track of the player's goes from about one place to about another.
    fn joined(&self, ends: [WorldPoint; 2]) -> bool {
        let by_slot: BTreeMap<u32, &rt3_kit::standing::Piece> =
            self.pieces().map(|one| (one.slot, one)).collect();
        let near = |one: &rt3_kit::standing::Piece, at: WorldPoint| {
            one.ends.iter().any(|end| distance(*end, at) <= TRACK_NEAR)
        };
        let mut open: Vec<u32> = by_slot
            .values()
            .filter(|one| near(one, ends[0]))
            .map(|one| one.slot)
            .collect();
        let mut seen: BTreeSet<u32> = open.iter().copied().collect();
        while let Some(slot) = open.pop() {
            let one = by_slot[&slot];
            if near(one, ends[1]) {
                return true;
            }
            let next = one.state.neighbors.iter().chain([&one.state.branch]);
            for slot in next.flatten() {
                if by_slot.contains_key(slot) && seen.insert(*slot) {
                    open.push(*slot);
                }
            }
        }
        false
    }

    /// Whether all pieces along some places are as they were asked to be.
    fn along(&self, order: &Value, is: impl Fn(&TrackState) -> bool) -> Option<bool> {
        let stretches = order["stretches"].as_array()?.iter();
        let mut all = stretches.flat_map(|one| one.as_array().into_iter().flatten());
        Some(all.all(|at| {
            let Some(at) = point(at) else {
                return false;
            };
            let nearest = self.pieces().min_by(|a, b| {
                let far = |one: &rt3_kit::standing::Piece| {
                    let [a, b] = one.ends.map(|end| distance(end, at));
                    a.min(b)
                };
                far(a).total_cmp(&far(b))
            });
            nearest.is_some_and(|one| is(&one.state))
        }))
    }

    /// Whether one of some places is at the place that is wanted: how far off the nearest is.
    fn found(places: impl Iterator<Item = WorldPoint>, at: Option<WorldPoint>) -> Found {
        let Some(at) = at else {
            return Found::Unknown;
        };
        let nearest = places
            .map(|one| distance(one, at))
            .min_by(|a, b| a.total_cmp(b));
        match nearest {
            Some(far) if far <= NEAR => Found::Stands(far),
            Some(far) if far <= FAR => Found::Elsewhere(far),
            _ => Found::Missing,
        }
    }

    fn trains_over(&self, stops: &[WorldPoint]) -> usize {
        let by_slot: BTreeMap<u32, WorldPoint> = (self.standing.stations.iter())
            .map(|one| (one.slot, one.at))
            .collect();
        let goes = |train: &&rt3_kit::standing::Train| {
            let at = train.stops.iter().filter_map(|stop| stop.station);
            let at: Vec<WorldPoint> = at.filter_map(|slot| by_slot.get(&slot).copied()).collect();
            train.owner == self.player
                && !stops.is_empty()
                && (stops.iter()).all(|stop| at.iter().any(|one| distance(*one, *stop) <= FAR))
        };
        self.standing.trains.iter().filter(goes).count()
    }

    /// What became of one order that was done.
    fn look(&self, order: &Value, answer: Option<&Value>) -> Found {
        let landed = answer.map(|one| &one["landed"]);
        // Where the other side says it is, else where it was wanted.
        let at = |value: &Value| {
            let there = landed.and_then(|landed| point(&landed["at"]));
            let there = there.or_else(|| landed.and_then(|one| point(&one["station"]["at"])));
            there.or_else(|| point(value))
        };
        let own = |kind: &str| {
            let kind = kind.to_string();
            let works = self.standing.works.iter();
            let own = works.filter(move |one| one.owner == self.player && one.kind == kind);
            own.map(|one| one.at)
        };
        let yes = |stands: bool| match stands {
            true => Found::Stands(0.0),
            false => Found::Missing,
        };
        match order["do"].as_str().unwrap_or_default() {
            "build-station" => {
                let stations = self.houses().filter(|one| Self::is_station(one));
                Self::found(stations.map(|one| one.at), at(&order["station"]["at"]))
            }
            "build-service" => {
                let others = self.houses().filter(|one| !Self::is_station(one));
                Self::found(others.map(|one| one.at), at(&order["side"]))
            }
            "lay-track" => {
                let points = order["points"].as_array();
                let points = landed
                    .and_then(|one| one["points"].as_array())
                    .filter(|points| points.len() > 1)
                    .or(points);
                let ends = points.and_then(|all| Some([point(all.first()?)?, point(all.last()?)?]));
                ends.map_or(Found::Unknown, |ends| yes(self.joined(ends)))
            }
            "double-track" => {
                let double = |one: &TrackState| one.layout != TrackLayout::Single;
                self.along(order, double).map_or(Found::Unknown, yes)
            }
            "hang-wire" => {
                let wire = |one: &TrackState| one.electric;
                self.along(order, wire).map_or(Found::Unknown, yes)
            }
            "buy-train" | "send-train" => {
                let stops = order["stops"].as_array().into_iter().flatten();
                let stops: Vec<WorldPoint> = stops.filter_map(|one| point(&one["at"])).collect();
                yes(self.trains_over(&stops) > 0)
            }
            "buy-industry" => {
                let one = &order["industry"];
                Self::found(own(one["file"].as_str().unwrap_or("")), at(&one["at"]))
            }
            "build-industry" => {
                Self::found(own(order["file"].as_str().unwrap_or("")), at(&order["at"]))
            }
            "sell-industry" => {
                let one = &order["industry"];
                let still = Self::found(own(one["file"].as_str().unwrap_or("")), at(&one["at"]));
                yes(!matches!(still, Found::Stands(_)))
            }
            _ => Found::Unknown,
        }
    }

    /// A line for each order, then the sums, and whether nothing is missing.
    fn compare(&self, orders: &[Value], answers: &[Value]) -> (String, bool) {
        let mut text = String::new();
        let mut right = true;
        let first = orders.first().filter(|one| !one["mirror"].is_null());
        for order in orders.iter().filter(|one| !one["do"].is_null()) {
            let answer = answers.iter().find(|one| one["order"] == order["order"]);
            let said = answer.and_then(|one| one["answer"].as_str());
            let mut line = json!({"order": order["order"], "do": order["do"]});
            let word = if matches!(said, Some("refused" | "skipped")) {
                line["why"] = answer.map_or(Value::Null, |one| one["why"].clone());
                "not-asked"
            } else {
                match self.look(order, answer) {
                    Found::Stands(off) => {
                        line["off"] = json!(off.round());
                        "stands"
                    }
                    Found::Elsewhere(off) => {
                        line["off"] = json!(off.round());
                        "elsewhere"
                    }
                    Found::Missing => {
                        right = false;
                        "missing"
                    }
                    Found::Unknown => "cannot-tell",
                }
            };
            line["is"] = json!(word);
            text.push_str(&format!("{line}\n"));
        }
        let trains = self.standing.trains.iter();
        let works = self.standing.works.iter();
        let has = json!({
            "cash": self.cash.map(|cash| cash.round() as i64),
            "stations": self.houses().filter(|one| Self::is_station(one)).count(),
            "trains": trains.filter(|one| one.owner == self.player).count(),
            "industries": works.filter(|one| one.owner == self.player).count(),
            "track": self.pieces().count(),
        });
        let expected = first.map_or(Value::Null, |one| one["expects"].clone());
        text.push_str(&format!("{}\n", json!({"has": has, "expected": expected})));
        (text, right)
    }
}

/// What a save has of something that was ordered, and how far from where it was wanted.
enum Found {
    Stands(f64),
    Elsewhere(f64),
    Missing,
    /// A save does not show it, or it is not looked at.
    Unknown,
}

/// Runs a command: its text, and whether all is as it should be.
pub fn run(command: &Command, choice: &Choice) -> Result<(String, bool), String> {
    match command {
        Command::Next(next) => {
            if let Some(path) = &next.memory {
                refuse_file_in_an_installation(next.path.as_deref(), path)?;
            }
            let mut memory = match &next.memory {
                Some(path) => Memory::read(path)?,
                None => Memory::default(),
            };
            if let Some(answers) = &next.answers {
                memory.learn(&lines(answers)?);
            }
            let text = think(next, choice, &mut memory)?;
            if let Some(path) = &next.memory {
                memory.write(path)?;
            }
            Ok((text, true))
        }
        Command::Check(check) => {
            let bytes = std::fs::read(&check.save)
                .map_err(|error| format!("{}: {error}", check.save.display()))?;
            let after = After::read(&bytes).ok_or("the save's railway does not read")?;
            let answers = match &check.answers {
                Some(path) => lines(path)?,
                None => Vec::new(),
            };
            Ok(after.compare(&lines(&check.orders)?, &answers))
        }
        Command::List(list) => {
            let path = list.path.as_deref();
            let saved =
                crate::session_cmd::saved_session(choice, path, &list.save, LONG, list.seed);
            let (start, _) = saved?;
            let began = start.calendar_minute().unwrap_or(0);
            let played = player::bot_for(start.clone(), list.months)?;
            let told = translate(start, played.0.orders(), &played.1, began)?;
            let (then, how) = (played.0.date(), played.0.outcome().describe());
            let then = then.map_or(String::new(), |date| date.to_string());
            eprintln!("rt3ctl: the bot's game stands in {then}: {how}");
            Ok((told.iter().map(|line| format!("{line}\n")).collect(), true))
        }
        Command::Play(play) => {
            let path = play.path.as_deref();
            if let Some(answers) = &play.answers {
                refuse_file_in_an_installation(path, answers)?;
            }
            let saved =
                crate::session_cmd::saved_session(choice, path, &play.save, LONG, play.seed);
            let (mut game, _) = saved?;
            let first = game.calendar_minute().unwrap_or(0) / MONTH / 12;
            // To the last day of the last year: with the next the books begin a new one.
            let until = (first + u64::from(play.years)) * 12 * MONTH - DAY;
            let answers = carry::Carrier::default().play(&mut game, &lines(&play.orders)?, until);
            if let Some(path) = &play.answers {
                let text: String = answers.iter().map(|line| format!("{line}\n")).collect();
                std::fs::write(path, text)
                    .map_err(|error| format!("{}: {error}", path.display()))?;
            }
            let books = game.books().ok_or("the game has no books")?;
            let last = game.date().map_or(0, |date| date.year as i32);
            Ok((years(&books, last, first as i32), true))
        }
        Command::Table(save) => {
            let bytes =
                std::fs::read(save).map_err(|error| format!("{}: {error}", save.display()))?;
            let now = calendar::read(&bytes).ok_or("the save's date does not read")?;
            let company = rt3_kit::money::read(&bytes).and_then(|start| start.company);
            let (books, _) = company.ok_or("the player has no company in this save")?;
            let since = i32::from(books.founded_year);
            Ok((years(&books, i32::from(now.current.year), since), true))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rt3_kit::profile::Profile;

    fn root() -> Option<PathBuf> {
        let root = std::env::var_os("RT3_HOME").map(PathBuf::from);
        if root.is_none() {
            eprintln!("RT3_HOME unset; skipping");
        }
        root
    }

    /// The bot's first months on *South East USA*, in a player's words: two stations, the line
    /// between them, a train over it, each naming what it needs.
    #[test]
    fn a_line_is_told_with_its_stations_and_its_train() {
        let Some(root) = root() else {
            return;
        };
        let map = "South East USA";
        let start = crate::session_cmd::new_map_session(&root, map, 1_200, 301, true).unwrap();
        let played = mirrored::turn(start.clone(), None, Vec::new()).unwrap();
        let orders =
            translate(start.clone(), played.session.orders(), &played.decisions, 0).unwrap();
        let first = |what: &str| orders.iter().find(|one| one["do"] == what).unwrap();
        let (station, line, train) = (
            first("build-station"),
            first("lay-track"),
            first("buy-train"),
        );
        assert_eq!(station["track"].as_array().unwrap().len(), 3);
        assert_eq!(line["towns"].as_array().unwrap().len(), 2, "{line}");
        assert_eq!(line["needs"].as_array().unwrap().len(), 2, "{line}");
        for end in line["ends"].as_array().unwrap() {
            assert!(end["station"]["at"].is_array(), "{line}");
        }
        assert_eq!(train["stops"].as_array().unwrap().len(), 2, "{train}");
        assert!(train["needs"].as_array().unwrap().contains(&line["order"]));
        assert!(train["cost"].as_i64().unwrap() > 0);
        // What it tried and took back does not cross, and nothing that stands is left out.
        let count = |what: &str| orders.iter().filter(|one| one["do"] == what).count();
        let now = &played.session;
        assert_eq!(count("build-station"), now.built_stations().len());
        assert_eq!(count("buy-train"), now.trains().len());
        assert_eq!(count("buy-industry"), now.industries_owned());
        // The next turn knows its trains, and nothing of another map.
        let kept = &played.kept;
        let mut later = now.clone();
        mirrored::run_on(&mut later, 29);
        let next = mirrored::turn(later, Some(kept), Vec::new()).unwrap();
        assert_eq!(next.kept["trains"][0]["since"], kept["trains"][0]["since"]);
        assert_eq!(next.kept["months"], 1);
        let other = crate::session_cmd::new_map_session(&root, "Ireland", 1_200, 7, true);
        assert!(mirrored::turn(other.unwrap(), Some(kept), Vec::new()).is_none());
        let spent: i64 = orders.iter().map(|one| one["cost"].as_i64().unwrap()).sum();
        assert!(spent > 0);
    }

    fn order(text: &str) -> Value {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn what_was_refused_is_left_alone_until_its_time() {
        let orders = [
            r#"{"order":1,"do":"build-station","station":{"at":[100.0,200.0]},"date":{"year":1875,"month":1,"day":1}}"#,
            r#"{"order":2,"do":"lay-track","towns":["Milan","Turin"],"date":{"year":1875,"month":1,"day":1}}"#,
            r#"{"order":3,"do":"double-track","date":{"year":1875,"month":1,"day":1}}"#,
            r#"{"order":4,"do":"buy-industry","industry":{"at":[5.0,6.0]},"date":{"year":1875,"month":1,"day":1}}"#,
            r#"{"order":5,"do":"buy-train","date":{"year":1875,"month":1,"day":1}}"#,
        ];
        let answers = [
            r#"{"order":1,"answer":"refused","why":"building"}"#,
            r#"{"order":2,"answer":"skipped","why":"other"}"#,
            r#"{"order":3,"answer":"refused","why":"adapter"}"#,
            r#"{"order":4,"answer":"refused","why":"money"}"#,
            r#"{"order":5,"answer":"done"}"#,
            r#"{"order":0,"event":"question"}"#,
        ];
        let mut memory = Memory {
            orders: orders.map(order).to_vec(),
            ..Memory::default()
        };
        memory.learn(&answers.map(order));
        let january = 1875 * 12 + 1;
        let refused = vec![
            (Shunned::Place([100.0, 200.0]), Some(january + 12)),
            (Shunned::Kind("double-track".to_string()), None),
            (Shunned::Industry([5.0, 6.0]), Some(january + 3)),
        ];
        assert_eq!(memory.refused, refused);

        let file = std::env::temp_dir().join(format!("rt3ctl-mirror-{}.json", std::process::id()));
        assert_eq!(Memory::read(&file), Ok(Memory::default()));
        memory.write(&file).unwrap();
        let again = Memory::read(&file);
        std::fs::remove_file(&file).unwrap();
        assert_eq!(again, Ok(memory));
    }

    /// From a save of the original: the same orders twice, none for what was refused, and the
    /// save itself has its own station and train where they are.
    #[test]
    fn a_save_gives_orders_and_can_be_looked_at() {
        let (Some(_), Some(save)) = (root(), crate::fixture_path("RT3_TRACK_SAVE")) else {
            eprintln!("RT3_TRACK_SAVE unset; skipping");
            return;
        };
        let next = |without: &str| Next {
            path: None,
            save: save.clone(),
            memory: None,
            answers: None,
            without: vec![without.to_string()],
        };
        let plain = Choice::default();
        let mut memory = Memory::default();
        let text = think(&next(""), &plain, &mut memory).unwrap();
        assert_eq!(
            text,
            think(&next(""), &plain, &mut Memory::default()).unwrap()
        );
        assert_eq!(text.lines().count(), memory.orders.len() + 1);
        let bought = |text: &str| text.contains("\"do\":\"buy-industry\"");
        assert!(bought(&text), "{text}");
        let without = think(&next("buy-industry"), &plain, &mut Memory::default()).unwrap();
        assert!(!bought(&without), "{without}");
        // One that is refused is not asked for in the next turn, another may be.
        let industry = |memory: &Memory| {
            let mut all = memory.orders.iter();
            let one = all.find(|one| one["do"] == "buy-industry");
            one.map(|one| (one["order"].clone(), one["industry"]["at"].clone()))
        };
        let (number, at) = industry(&memory).unwrap();
        memory.learn(&[json!({"order": number, "answer": "refused", "why": "other"})]);
        think(&next(""), &plain, &mut memory).unwrap();
        assert_ne!(industry(&memory).map(|(_, at)| at), Some(at));

        let bytes = std::fs::read(&save).unwrap();
        let after = After::read(&bytes).unwrap();
        let stations: Vec<WorldPoint> = after
            .houses()
            .filter(|one| After::is_station(one))
            .map(|one| one.at)
            .collect();
        let [a, b] = stations[..] else {
            panic!("{stations:?}");
        };
        let orders = [
            json!({"order": 1, "do": "build-station", "station": {"at": a}}),
            json!({"order": 2, "do": "lay-track", "points": [a, b]}),
            json!({"order": 3, "do": "buy-train", "stops": [{"at": a}, {"at": b}]}),
        ];
        let (text, right) = after.compare(&orders, &[]);
        assert!(right, "{text}");
        assert_eq!(text.matches("stands").count(), 3, "{text}");
        let away = [a[0] + 2_000.0, a[1]];
        let wrong = json!({"order": 1, "do": "build-station", "station": {"at": away}});
        let (text, right) = after.compare(std::slice::from_ref(&wrong), &[]);
        assert!(!right && text.contains("missing"), "{text}");
        let refused = json!({"order": 1, "answer": "refused", "why": "water"});
        let (text, right) = after.compare(&[wrong], &[refused]);
        assert!(right && text.contains("not-asked"), "{text}");
    }

    /// A save of 1.06 is played on by its own rules, and not by those of 1.05.
    #[test]
    fn a_save_of_106_gives_orders_under_its_profile() {
        let saves = ["RT3_CONTROL_SAVE_106", "RT3_CONTROL_SAVE_106_FULL"].map(crate::fixture_path);
        let profiles = [Profile::Community106, Profile::Community106Full];
        for (save, profile) in saves.into_iter().zip(profiles) {
            let root = std::env::var_os(profile.root_variable());
            let (Some(save), Some(_)) = (save, root) else {
                eprintln!("a save of 1.06 or its installation is not there; skipping");
                continue;
            };
            let next = Next {
                path: None,
                save,
                memory: None,
                answers: None,
                without: Vec::new(),
            };
            let of = |choice: &Choice| think(&next, choice, &mut Memory::default());
            let text = of(&Choice::of(profile)).unwrap();
            let first = order(text.lines().next().unwrap());
            assert_eq!(first["rules"], "1.06", "{text}");
            assert!(first["orders"].as_u64() > Some(0), "{text}");
            assert!(of(&Choice::default()).is_err());
        }
    }

    /// The bot's first year on a map, told in the protocol's words and carried out by them from
    /// the same start: the same railway stands, for the same money.
    #[test]
    fn a_list_of_orders_builds_the_same_railway_again() {
        let Some(root) = root() else {
            return;
        };
        let map = "South East USA";
        let start = crate::session_cmd::new_map_session(&root, map, 1_200, 301, true).unwrap();
        let began = start.calendar_minute().unwrap();
        let (played, written) = player::bot_for(start.clone(), 12).unwrap();
        let orders = translate(start.clone(), played.orders(), &written, began).unwrap();
        let mut again = start;
        let until = played.calendar_minute().unwrap();
        let answers = carry::Carrier::default().play(&mut again, &orders, until);
        let not_done: Vec<&Value> = answers
            .iter()
            .filter(|one| one["answer"] != "done" && one["why"] != "adapter")
            .collect();
        assert!(not_done.is_empty(), "{not_done:?}");
        assert!(orders.iter().any(|one| one["do"] == "lay-track"));
        let railway = |game: &Session| {
            // The protocol tells places to a hundredth of a unit.
            let near = |at: WorldPoint| at.map(|part| part.round() as i64);
            let stations = game.built_stations().iter().map(|one| near(one.at));
            (
                stations.collect::<Vec<_>>(),
                game.trains().len(),
                game.industries_owned(),
            )
        };
        assert_eq!(railway(&again), railway(&played));
        let track = |game: &Session| game.track_pieces(None) as f64;
        assert!((track(&again) / track(&played) - 1.0).abs() < 0.02);
        let worth = |game: &Session| game.books().unwrap().book_value(0).unwrap();
        assert!((worth(&again) / worth(&played) - 1.0).abs() < 0.05);
        let told = years(&again.books().unwrap(), 1836, 1835);
        assert_eq!(told.lines().count(), 2, "{told}");
    }

    /// What the bot gives up of a railway has its words too, and can be left out by them.
    #[test]
    fn what_is_taken_down_has_a_word() {
        let stretches = vec![engine::track::Stretch {
            path: 0,
            from: 0,
            to: 1,
        }];
        let orders = [
            (SessionOrder::TakeDownTrack { stretches }, "take-down-track"),
            (
                SessionOrder::TakeDownStation { station: 1 },
                "take-down-station",
            ),
            (
                SessionOrder::TakeDownService { building: 1 },
                "take-down-service",
            ),
            (
                SessionOrder::TakeDownBuilding { building: 1 },
                "take-down-building",
            ),
        ];
        for (order, kind) in orders {
            assert_eq!(word(&order), Some(kind));
        }
    }
}
