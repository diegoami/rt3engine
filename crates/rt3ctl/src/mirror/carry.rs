//! Carries a list of orders out in a game of this engine by the places they name, as another
//! game's adapter does there (`docs/mirror-protocol.md`): so the same list can be played in
//! both (`docs/evidence/bot-against-lab-v1.md`, level 1).

use std::collections::BTreeMap;

use engine::carriage::CargoChoice;
use engine::laying::{BridgeChoice, Laying, Tunnels};
use engine::money::Deal;
use engine::services::Serves;
use engine::session::{Refusal, Session, SessionOrder, StationSize};
use engine::track::{distance, station_track, WorldPoint};
use serde_json::{json, Value};

use super::{date_of, point, station, MONTH};
use crate::player::mirrored::run_on;

/// So far from where it was wanted a thing may be put, in world units: a cell. And so far apart
/// are the spots that are tried.
const NEAR: f64 = 92.0;
const STEP: f64 = 23.0;
/// The ticks a train stands at a stop, as the window's do.
const DWELL: u64 = 5;

/// Why an order was not carried out, by the protocol's words.
struct No(&'static str, String);

fn refused(refusal: &Refusal) -> No {
    let said = format!("{refusal:?}");
    let has = |words: &[&str]| words.iter().any(|word| said.contains(word));
    let why = if has(&["TooExpensive", "Cash", "Credit", "Rating"]) {
        "money"
    } else if has(&["InWater"]) {
        "water"
    } else if has(&["Overlaps", "CrossesFootprint"]) {
        "building"
    } else if has(&["OutsideMap"]) {
        "edge"
    } else if has(&["NoTrackLeft", "ManyBonds", "Limit"]) {
        "limit"
    } else if has(&["Access", "Barred", "NoRight"]) {
        "rights"
    } else if has(&["NotOnSale"]) {
        "not-yet"
    } else {
        "other"
    };
    No(why, said.chars().take(200).collect())
}

/// What a list of orders has built, by the order's number.
#[derive(Default)]
pub(super) struct Carrier {
    trains: BTreeMap<u64, usize>,
    works: BTreeMap<u64, usize>,
    done: BTreeMap<u64, bool>,
}

impl Carrier {
    /// Carries the orders of a list out, each at its date, and runs on to a minute of the game.
    /// The answers.
    pub fn play(&mut self, game: &mut Session, orders: &[Value], until: u64) -> Vec<Value> {
        let mut answers = Vec::new();
        for order in orders.iter().filter(|one| !one["do"].is_null()) {
            let part = |name: &str| order["date"][name].as_u64().unwrap_or(1);
            let day = (part("year") * 12 + part("month") - 1) * MONTH + (part("day") - 1) * 1_440;
            to_minute(game, day.min(until));
            answers.push(self.answer(game, order));
        }
        to_minute(game, until);
        answers
    }

    fn answer(&mut self, game: &mut Session, order: &Value) -> Value {
        let number = order["order"].as_u64().unwrap_or(0);
        let needs = order["needs"].as_array().into_iter().flatten();
        let mut needs = needs.filter_map(Value::as_u64);
        let missing = needs.any(|one| self.done.get(&one) == Some(&false));
        let before = game.player().cash;
        let date = date_of(game.calendar_minute().unwrap_or(0));
        let mut answer = json!({"order": number, "date": date});
        let done = match missing {
            true => Err(None),
            false => self.carry(game, order, number).map_err(Some),
        };
        self.done.insert(number, done.is_ok());
        match done {
            Ok(landed) => {
                answer["answer"] = json!("done");
                answer["landed"] = landed;
            }
            Err(None) => answer["answer"] = json!("skipped"),
            Err(Some(No(why, said))) => {
                answer["answer"] = json!("refused");
                answer["why"] = json!(why);
                answer["said"] = json!(said);
            }
        }
        answer["cost"] = json!((before - game.player().cash).round() as i64);
        answer["cash"] = json!(game.player().cash.round() as i64);
        answer
    }

    fn carry(&mut self, game: &mut Session, order: &Value, number: u64) -> Result<Value, No> {
        let nothing = |what: &str| No("not-there", what.to_string());
        let apply = |game: &mut Session, order| game.apply(order).map_err(|why| refused(&why));
        let deal = |game: &mut Session, deal| {
            let done = game.apply(SessionOrder::Deal(deal));
            done.map(|()| json!({})).map_err(|why| refused(&why))
        };
        match order["do"].as_str().unwrap_or_default() {
            "build-station" => {
                let at = point(&order["station"]["at"]).ok_or_else(|| nothing("the place"))?;
                let size = order["size"].as_str().and_then(StationSize::named);
                let size = size.unwrap_or_default();
                if let Some(on) = point(&order["on_track"]) {
                    let spot = game.network().spot_near(on);
                    let spot = spot.filter(|spot| distance(spot.at, on) <= 2.0 * NEAR);
                    let spot = spot.ok_or_else(|| nothing("the track"))?;
                    let side = |flipped: bool| {
                        let (middle, _) = engine::track::station_on_track(&spot, flipped);
                        distance(middle, at)
                    };
                    let nearer = side(true) < side(false);
                    let mut last = None;
                    for flipped in [nearer, !nearer] {
                        let order = SessionOrder::BuildStationOnTrack {
                            path: spot.path,
                            at: spot.at,
                            flipped,
                            size,
                        };
                        match apply(game, order) {
                            Ok(()) => return Ok(landed(game)),
                            Err(why) => last = Some(why),
                        }
                    }
                    return Err(last.expect("both sides were tried"));
                }
                let heading = order["heading"].as_f64().unwrap_or(0.0);
                let mut first = None;
                for at in around(at) {
                    let order = SessionOrder::BuildTracksideStation { at, heading, size };
                    match apply(game, order) {
                        Ok(()) => return Ok(landed(game)),
                        Err(No("money", said)) => return Err(No("money", said)),
                        Err(why) => first = first.or(Some(why)),
                    }
                }
                Err(first.expect("the place itself was tried"))
            }
            "lay-track" => {
                let word = |name: &str| order[name].as_str().unwrap_or_default();
                let named =
                    |name: &str| BridgeChoice::ALL.into_iter().find(|one| one.name() == name);
                let digs = |name: &str| Tunnels::ALL.into_iter().find(|one| one.name() == name);
                let laying = Laying {
                    double: order["double"] == true,
                    electric: order["electric"] == true,
                    bridge: named(word("bridge")).unwrap_or_default(),
                    tunnels: digs(word("tunnels")).unwrap_or_default(),
                    overpasses: order["overpasses"] == true,
                    ..Laying::default()
                };
                let ends = order["ends"]
                    .as_array()
                    .ok_or_else(|| nothing("the ends"))?;
                let [a, b] = ends.as_slice() else {
                    return Err(nothing("the ends"));
                };
                // Where it begins at the company's own line any station of that line will do: the
                // way is looked for from all of its track.
                let near = |end: &Value| -> Vec<usize> {
                    let own = point(&end["station"]["at"]);
                    if let Some(id) = own.and_then(|at| station_near(game, at)) {
                        return vec![id];
                    }
                    let Some(at) = point(&end["track"]) else {
                        return Vec::new();
                    };
                    let all = game.built_stations().iter();
                    let mut all: Vec<(usize, f64)> =
                        all.map(|one| (one.id, distance(one.at, at))).collect();
                    all.sort_by(|a, b| a.1.total_cmp(&b.1));
                    all.into_iter().map(|(id, _)| id).collect()
                };
                let [from, to] = [near(a), near(b)];
                let pairs = from.iter().flat_map(|a| to.iter().map(move |b| [*a, *b]));
                let pairs: Vec<[usize; 2]> = pairs.filter(|[a, b]| a != b).take(4).collect();
                let mut last = No("not-there", "a station of the line".to_string());
                for [a, b] in pairs {
                    match game.way_between(a, b, laying) {
                        Ok(path) => {
                            let points = json!([path.points.first(), path.points.last()]);
                            let used = laying.used(&path.points, &game.track_world());
                            let order = match used == Laying::default() {
                                true => SessionOrder::BuildTrackPath(path),
                                false => SessionOrder::LayTrack { path, laying: used },
                            };
                            match apply(game, order) {
                                Ok(()) => return Ok(json!({"points": points})),
                                Err(why) => last = why,
                            }
                        }
                        Err(why) => last = No("track", format!("{why:?}")),
                    }
                }
                Err(last)
            }
            "build-service" => {
                let serves = order["what"].as_str().and_then(Serves::named);
                let serves = serves.ok_or_else(|| nothing("the kind"))?;
                let on = point(&order["on_track"]).ok_or_else(|| nothing("the place"))?;
                let spot = game.service_spot(serves, point(&order["side"]).unwrap_or(on));
                let spot = spot.filter(|(spot, _)| distance(spot.at, on) <= 2.0 * NEAR);
                let (spot, flipped) = spot.ok_or_else(|| nothing("the track"))?;
                let (path, at) = (spot.path, spot.at);
                apply(
                    game,
                    SessionOrder::BuildService {
                        serves,
                        path,
                        at,
                        flipped,
                    },
                )?;
                Ok(json!({"at": at}))
            }
            "buy-train" => {
                let locomotive = &order["locomotive"]["file"];
                let locomotive = locomotive
                    .as_str()
                    .ok_or_else(|| nothing("the locomotive"))?;
                let stops = self.stops(game, order)?;
                let count = order["cars"].as_u64().unwrap_or(8) as usize;
                let bought = SessionOrder::BuyTrain {
                    locomotive: locomotive.to_string(),
                    cars: vec!["Boxcar".to_string(); count],
                };
                apply(game, bought)?;
                let train = game.trains().iter().map(|one| one.id).max();
                let train = train.ok_or_else(|| nothing("the train"))?;
                self.trains.insert(number, train);
                if !stops.is_empty() {
                    let dwell_ticks = DWELL;
                    apply(
                        game,
                        SessionOrder::AssignSchedule {
                            train,
                            stops,
                            dwell_ticks,
                        },
                    )?;
                }
                Ok(json!({"number": game.trains().len()}))
            }
            "send-train" => {
                let train = self.train(game, &order["train"])?;
                let (stops, dwell_ticks) = (self.stops(game, order)?, DWELL);
                apply(
                    game,
                    SessionOrder::AssignSchedule {
                        train,
                        stops,
                        dwell_ticks,
                    },
                )?;
                Ok(json!({}))
            }
            "train-takes" => {
                let train = self.train(game, &order["train"])?;
                let at = point(&order["station"]["at"]);
                let cargo = match &order["takes"] {
                    Value::Array(names) => {
                        let names = names.iter().filter_map(Value::as_str);
                        CargoChoice::Named(names.map(str::to_string).collect())
                    }
                    one if one == "goods" => CargoChoice::Goods,
                    one if one == "express" => CargoChoice::Express,
                    _ => CargoChoice::AsItComes,
                };
                let station = at.and_then(|at| station_near(game, at));
                apply(
                    game,
                    SessionOrder::ChooseCargo {
                        train,
                        station,
                        cargo,
                    },
                )?;
                Ok(json!({}))
            }
            "retire-train" => {
                let train = self.train(game, &order["train"])?;
                apply(game, SessionOrder::RetireTrain { train })?;
                Ok(json!({}))
            }
            what @ ("buy-industry" | "sell-industry") => {
                let one = &order["industry"];
                let made = one["made_by"]
                    .as_u64()
                    .and_then(|made| self.works.get(&made));
                let found = made.copied().or_else(|| {
                    let at = point(&one["at"])?;
                    let all = game.industries().into_iter();
                    let same = all.filter(|works| one["file"] == works.kind.as_str());
                    let near = same.map(|works| (works.works, distance(works.at, at)));
                    let near = near.filter(|(_, far)| *far <= NEAR);
                    near.min_by(|a, b| a.1.total_cmp(&b.1))
                        .map(|(works, _)| works)
                });
                let works = found.ok_or_else(|| nothing("the industry"))?;
                let order = match what {
                    "buy-industry" => SessionOrder::BuyIndustry { works },
                    _ => SessionOrder::SellIndustry { works },
                };
                apply(game, order)?;
                Ok(json!({"at": one["at"]}))
            }
            "build-industry" => {
                let kind = order["file"].as_str().unwrap_or_default().to_string();
                let heading = order["heading"].as_f64().unwrap_or(0.0);
                let at = point(&order["at"]).ok_or_else(|| nothing("the place"))?;
                let mut first = None;
                for at in around(at) {
                    let kind = kind.clone();
                    match apply(game, SessionOrder::BuildIndustry { kind, at, heading }) {
                        Ok(()) => {
                            let built = game.built_industries().last().map(|one| one.works);
                            self.works.extend(built.map(|works| (number, works)));
                            return Ok(json!({"at": at}));
                        }
                        Err(why) => first = first.or(Some(why)),
                    }
                }
                Err(first.expect("the place itself was tried"))
            }
            "take-down-building" => {
                let at = point(&order["building"]["at"]).ok_or_else(|| nothing("the place"))?;
                let building = game
                    .building_at(at)
                    .ok_or_else(|| nothing("the building"))?;
                let building = building.building;
                apply(game, SessionOrder::TakeDownBuilding { building })?;
                Ok(json!({"at": at}))
            }
            "buy-access" => {
                let territory = order["territory"]["id"].as_i64().unwrap_or(-1) as i32;
                apply(game, SessionOrder::BuyAccess { territory })?;
                Ok(json!({}))
            }
            "issue-bond" => deal(game, Deal::IssueBond),
            "repay-bond" => {
                let rate = order["bond"]["rate"].as_f64().unwrap_or(0.0);
                let books = game.books().ok_or_else(|| nothing("the bond"))?;
                let bonds = books.bonds.iter().enumerate();
                let far = |one: f32| (f64::from(one) * 100.0 - rate).abs();
                let one = bonds.min_by(|a, b| far(a.1.rate).total_cmp(&far(b.1.rate)));
                let index = one
                    .map(|(index, _)| index)
                    .ok_or_else(|| nothing("the bond"))?;
                deal(game, Deal::RepayBond(index))
            }
            "set-dividend" => deal(
                game,
                Deal::SetDividend(order["cents"].as_u64().unwrap_or(0) as u32),
            ),
            "issue-shares" => deal(game, Deal::IssueShares),
            "buy-back-shares" => deal(game, Deal::BuyBackShares),
            what @ ("buy-shares" | "sell-shares") => {
                let shares = order["shares"].as_i64().unwrap_or(0);
                let company = order["of"]["id"].as_u64().map(|id| id as u32);
                deal(
                    game,
                    match (what, company) {
                        ("buy-shares", None) => Deal::BuyShares(shares),
                        ("buy-shares", Some(company)) => Deal::BuySharesOf { company, shares },
                        (_, None) => Deal::SellShares(shares),
                        (_, Some(company)) => Deal::SellSharesOf { company, shares },
                    },
                )
            }
            "offer-merger" => {
                let company = order["company"]["id"].as_u64().unwrap_or(0) as u32;
                let price = order["price"].as_i64().unwrap_or(0);
                deal(game, Deal::OfferMerger { company, price })
            }
            "declare-bankruptcy" => deal(game, Deal::Bankruptcy),
            // Those take a stretch of track that is laid as it was thought, and here it may lie
            // elsewhere.
            other => Err(No("adapter", other.to_string())),
        }
    }

    fn train(&self, game: &Session, named: &Value) -> Result<usize, No> {
        let made = named["made_by"].as_u64().map(|made| self.trains.get(&made));
        let nth = named["number"].as_u64().and_then(|number| {
            let trains = game.trains();
            trains
                .get((number as usize).checked_sub(1)?)
                .map(|one| one.id)
        });
        let found = made.map_or(nth, |train| train.copied());
        found.ok_or_else(|| No("not-there", "the train".to_string()))
    }

    fn stops(&self, game: &Session, order: &Value) -> Result<Vec<usize>, No> {
        let stops = order["stops"].as_array().into_iter().flatten();
        let ids = stops.map(|stop| {
            let id = point(&stop["at"]).and_then(|at| station_near(game, at));
            id.ok_or_else(|| No("not-there", format!("the station {}", stop["name"])))
        });
        ids.collect()
    }
}

/// Lets a game run on to a minute.
fn to_minute(game: &mut Session, minute: u64) {
    let now = game.calendar_minute().unwrap_or(minute);
    let ticks = u64::from(game.rules().ticks_per_month);
    run_on(game, minute.saturating_sub(now) * ticks / MONTH);
}

/// The station that stands about where one is named.
fn station_near(game: &Session, at: WorldPoint) -> Option<usize> {
    let all = game.built_stations().iter();
    let all = all.map(|one| (one.id, distance(one.at, at)));
    let near = all.filter(|(_, far)| *far <= 2.0 * NEAR);
    near.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(id, _)| id)
}

/// The station that was built last, as an answer tells of it.
fn landed(game: &Session) -> Value {
    let Some(one) = game.built_stations().last() else {
        return json!({});
    };
    let mut named = station(game, one.id).unwrap_or_default();
    named["heading"] = json!(one.heading);
    named["stop"] = json!(station_track(one.at, one.heading)[1]);
    json!({"station": named})
}

/// A place and those round it within a cell, the nearest first.
fn around(at: WorldPoint) -> Vec<WorldPoint> {
    let reach = (NEAR / STEP) as i32;
    let steps = (-reach..=reach).flat_map(|x| (-reach..=reach).map(move |z| [x, z]));
    let places = steps.map(|step| [0, 1].map(|axis| at[axis] + f64::from(step[axis]) * STEP));
    let mut places: Vec<WorldPoint> = places.filter(|one| distance(*one, at) <= NEAR).collect();
    places.sort_by(|a, b| distance(*a, at).total_cmp(&distance(*b, at)));
    places
}
