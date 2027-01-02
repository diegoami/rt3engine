//! What the bot knows of a game, written down and read again: a game can go on from one save
//! to the next, or in another program between them (`docs/mirror-protocol.md`), and the bot
//! goes on as if nothing had been (#737). Things are named by their places, for their numbers
//! may be others in the next session, and trains by their order. What it looks up again anyway
//! is left out.

use std::collections::{BTreeMap, BTreeSet};

use engine::carriage::Goods;
use engine::session::Session;
use engine::track::{distance, WorldPoint};
use serde_json::{json, Value};

use super::idle::Thing;
use super::{Heading, Player, Service, Sight, Style, Town};

/// The version of what is written.
const VERSION: u32 = 2;
/// A thing is the one that was meant within two cells of its place: another game may have put it
/// beside the spot that was asked for.
const SAME: f64 = 184.0;
/// The minutes of a month.
const MONTH: u64 = 40_320;

/// What went before the session.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Past {
    pub ticks: u64,
    pub months: u32,
}

/// A number, so that it is read again to the last bit.
pub(super) fn exact(number: f64) -> Value {
    json!(format!("{number:?}"))
}

pub(super) fn number(value: &Value) -> Option<f64> {
    value.as_str()?.parse().ok()
}

pub(super) fn at(place: WorldPoint) -> Value {
    json!(place.map(|part| format!("{part:?}")))
}

pub(super) fn place(value: &Value) -> Option<WorldPoint> {
    let [x, z] = value.as_array()?.as_slice() else {
        return None;
    };
    Some([number(x)?, number(z)?])
}

pub(super) fn whole(value: &Value) -> Option<usize> {
    usize::try_from(value.as_u64()?).ok()
}

fn pair(value: &Value) -> Option<[usize; 2]> {
    let [a, b] = value.as_array()?.as_slice() else {
        return None;
    };
    Some([whole(a)?, whole(b)?])
}

pub(super) fn list<T>(value: &Value, read: impl Fn(&Value) -> Option<T>) -> Option<Vec<T>> {
    value.as_array()?.iter().map(read).collect()
}

/// One of a list or nothing.
fn maybe<T>(value: &Value, read: impl Fn(&Value) -> Option<T>) -> Option<Option<T>> {
    match value.is_null() {
        true => Some(None),
        false => read(value).map(Some),
    }
}

/// The nearest of some things to a place, if it is near enough to be the one.
fn nearest<T>(all: impl Iterator<Item = (T, WorldPoint)>, to: WorldPoint) -> Option<T> {
    let near = all.map(|(one, at)| (one, distance(at, to)));
    let near = near.filter(|(_, far)| *far <= SAME);
    near.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(one, _)| one)
}

fn stations(session: &Session) -> Vec<(usize, WorldPoint)> {
    let all = session.built_stations().iter();
    all.map(|one| (one.id, one.at)).collect()
}

/// The company's towers and sheds of the railway it began with.
fn services(session: &Session) -> Vec<(usize, WorldPoint)> {
    let Some(own) = session.own_standing() else {
        return Vec::new();
    };
    let all = own.buildings.iter().enumerate();
    let serve =
        all.filter(|(_, one)| !matches!(one.service, engine::standing::Service::Station(_)));
    serve.map(|(index, one)| (index, one.at)).collect()
}

fn works(session: &Session) -> Vec<(usize, WorldPoint)> {
    let all = session.industries().into_iter();
    all.map(|one| (one.works, one.at)).collect()
}

/// A train by what is seen of it: its locomotive and where it goes.
fn look(session: &Session) -> Vec<(usize, String, Vec<WorldPoint>)> {
    let trains = session.trains().into_iter();
    let looks = trains.map(|train| {
        let stops = train.route.map(|(_, schedule)| {
            let stops = schedule.stops.iter();
            let at = stops.filter_map(|stop| Some(session.any_station(stop.station.slot)?.at));
            at.collect()
        });
        let engine = train.consist.locomotive.clone();
        (train.id, engine, stops.unwrap_or_default())
    });
    looks.collect()
}

impl Player {
    /// All it knows.
    pub(crate) fn keep(&self) -> Value {
        let there = |all: &[(usize, WorldPoint)], id: usize| {
            all.iter().find(|one| one.0 == id).map(|one| at(one.1))
        };
        let (stations, services, works) = (
            stations(&self.session),
            services(&self.session),
            works(&self.session),
        );
        let towns = self.towns.iter().map(|town| {
            let goods = town.goods.iter();
            let goods = goods.map(|one| json!([one.cargo, exact(one.loads), one.price]));
            let travellers = town.travellers.iter();
            let travellers =
                travellers.map(|one| json!([one.cargo, one.to, exact(one.loads), exact(one.fare)]));
            json!({
                "name": town.name,
                "goods": goods.collect::<Vec<_>>(),
                "travellers": travellers.collect::<Vec<_>>(),
                "station": town.station.and_then(|id| {
                    let stood = || self.stood.get(&id).map(|one| at(*one));
                    there(&stations, id).or_else(stood)
                }),
                "number": town.station,
                "shut": town.shut,
                "closed": town.closed.map(|(id, price)| json!([id, exact(price)])),
                // A stop at an industry stands after the towns of the map.
                "works": town.works.map(|_| at(town.at)),
                "made": town.made.iter().map(|(cargo, loads)| json!([cargo, exact(*loads)])).collect::<Vec<_>>(),
                "industry": town.works.and_then(|id| there(&works, id)),
            })
        });
        let looks = look(&self.session);
        // All of them, also those that it does not look after: of two that look alike the order
        // tells which is which.
        let fleet = looks.iter().map(|(_, engine, stops)| {
            let stops: Vec<Value> = stops.iter().map(|stop| at(*stop)).collect();
            json!({"locomotive": engine, "stops": stops})
        });
        let trains = self.services.iter().filter_map(|one| {
            let index = looks.iter().position(|look| look.0 == one.train)?;
            let earned = one
                .earned
                .iter()
                .map(|(when, net)| json!([when, exact(*net)]));
            let account = one.account.iter();
            let account =
                account.map(|(when, came, paid)| json!([when, exact(*came), exact(*paid)]));
            Some(json!({
                "train": index,
                "ends": one.ends,
                "since": one.since,
                "earned": earned.collect::<Vec<_>>(),
                "account": account.collect::<Vec<_>>(),
                "stood": [exact(one.stood.0), exact(one.stood.1)],
                "moved": one.moved,
                "hoped": exact(one.hoped),
                "asked": one.asked.as_ref().map(|(cargo, loads)| json!([cargo, exact(*loads)])),
            }))
        });
        let thing = |one: &Thing| match one {
            Thing::Piece(middle) => Some(json!({"piece": middle})),
            Thing::Station(id) => Some(json!({"station": there(&stations, *id)?})),
            Thing::Service(index) => Some(json!({"service": there(&services, *index)?})),
        };
        let idle = |all: &BTreeSet<Thing>| all.iter().filter_map(thing).collect::<Vec<_>>();
        let waits = self
            .waits
            .iter()
            .map(|(month, place)| json!([month, at(*place)]));
        let built = self
            .works
            .iter()
            .filter_map(|(id, cargo, since)| Some(json!([there(&works, *id)?, cargo, since])));
        let came = self.came.iter().map(|(want, all)| {
            let all: Vec<Value> = all.iter().map(|one| exact(*one)).collect();
            json!([want, all])
        });
        let goods = self.goods.iter();
        let goods = goods.map(|(cargo, sum)| json!([cargo, exact(sum.0), exact(sum.1)]));
        json!({
            "bot_memory": VERSION,
            "bot": super::BOT_VERSION,
            "ticks": self.now(),
            "months": self.month(),
            "minute": self.session.calendar_minute(),
            "start": self.start,
            "year": self.year(),
            "sight": self.sight.as_ref().map(|sight| sight.keep(exact)),
            "place": self.place.iter().collect::<Vec<_>>(),
            "laid": self.laid.map(exact),
            "towns": towns.collect::<Vec<_>>(),
            "fleet": fleet.collect::<Vec<_>>(),
            "trains": trains.collect::<Vec<_>>(),
            "apart": self.apart,
            "searched": self.searched.iter().collect::<Vec<_>>(),
            "made_room": self.made_room.iter().collect::<Vec<_>>(),
            "dear": self.dear.iter().map(|(key, cost)| json!([key, exact(*cost)])).collect::<Vec<_>>(),
            "short": self.short.iter().collect::<Vec<_>>(),
            "let_lay": self.let_lay,
            "waits": waits.collect::<Vec<_>>(),
            "lands": self.lands,
            "held": self.held,
            "hurries": self.hurries,
            "came": came.collect::<Vec<_>>(),
            "seen": self.seen,
            "stood_at": exact(self.stood_at),
            "works": built.collect::<Vec<_>>(),
            "full": self.full,
            "kept": self.kept.iter().collect::<Vec<_>>(),
            "idle": self.idle.iter().map(idle).collect::<Vec<_>>(),
            "goods": goods.collect::<Vec<_>>(),
            "trips": self.trips_seen,
        })
    }

    /// The bot again, in a session that goes on from there. `None` where that is not the same
    /// map, or what is written does not read.
    /// `same` says that it is the very session that was written of, and not one of a save.
    pub(crate) fn again(
        session: Session,
        style: Style,
        kept: &Value,
        same: bool,
    ) -> Option<Player> {
        if kept["bot_memory"] != VERSION || kept["bot"] != super::BOT_VERSION {
            return None;
        }
        let start = i32::try_from(kept["start"].as_i64()?).ok()?;
        let mut bot = Player::new(session, style, start);
        let towns = kept["towns"].as_array()?;
        let industry = works(&bot.session);
        for kept in towns.iter().skip(bot.towns.len()) {
            let own = maybe(&kept["industry"], place)?;
            let own = own.and_then(|at| nearest(industry.iter().copied(), at));
            bot.towns.push(Town {
                name: kept["name"].as_str()?.to_string(),
                at: place(&kept["works"])?,
                goods: Vec::new(),
                travellers: Vec::new(),
                station: None,
                shut: false,
                closed: None,
                // One that is closed has no number that any has.
                works: Some(own.unwrap_or(usize::MAX)),
                made: Vec::new(),
            });
        }
        let named = |(town, kept): (&Town, &Value)| kept["name"] == town.name.as_str();
        if towns.len() != bot.towns.len() || !bot.towns.iter().zip(towns).all(named) {
            return None;
        }
        // What has passed since is told by the calendar: a session of another save begins anew
        // to count.
        let then = kept["minute"].as_u64().zip(bot.session.calendar_minute());
        let (ticks, months) = then.map_or((0, 0), |(then, now)| {
            let ticks = u64::from(bot.session.rules().ticks_per_month);
            let whole = (now / MONTH).saturating_sub(then / MONTH);
            (now.saturating_sub(then) * ticks / MONTH, whole)
        });
        let ticks = kept["ticks"].as_u64()? + ticks;
        let months = u32::try_from(kept["months"].as_u64()? + months).ok()?;
        bot.past = Past {
            ticks: ticks.saturating_sub(bot.session.tick()),
            months: months.saturating_sub(bot.session.month()),
        };
        let stations = stations(&bot.session);
        let find =
            |all: &[(usize, WorldPoint)], to: &Value| nearest(all.iter().copied(), place(to)?);
        let mut stood = BTreeMap::new();
        for (index, (town, kept)) in bot.towns.iter_mut().zip(towns).enumerate() {
            town.goods = list(&kept["goods"], |one| {
                Some(Goods {
                    cargo: one[0].as_str()?.to_string(),
                    loads: number(&one[1])?,
                    price: i32::try_from(one[2].as_i64()?).ok()?,
                })
            })?;
            town.travellers = list(&kept["travellers"], |one| {
                Some(Heading {
                    cargo: one[0].as_str()?.to_string(),
                    to: whole(&one[1])?,
                    loads: number(&one[2])?,
                    fare: number(&one[3])?,
                })
            })?;
            // An event can take a station away for some years and give it back. Until then it has
            // a number that none has, and its place is remembered.
            let gone = || match same {
                true => whole(&kept["number"]),
                false => Some(usize::MAX - index),
            };
            let was = place(&kept["station"]);
            town.station = was.and_then(|_| find(&stations, &kept["station"]).or_else(gone));
            stood.extend(town.station.zip(was));
            // One that was written by a version that did not know it has none.
            let made = maybe(&kept["made"], |all| {
                list(all, |one| {
                    Some((one[0].as_str()?.to_string(), number(&one[1])?))
                })
            });
            town.made = made?.unwrap_or_default();
            town.shut = kept["shut"].as_bool()?;
            town.closed = maybe(&kept["closed"], |one| {
                Some((i32::try_from(one[0].as_i64()?).ok()?, number(&one[1])?))
            })?;
        }
        bot.stood = stood;
        bot.services = trains(&bot.session, &kept["fleet"], &kept["trains"])?;
        bot.sight = maybe(&kept["sight"], |one| Sight::again(one, number))?;
        bot.place = pairs(&kept["place"], whole, whole)?;
        let laid = list(&kept["laid"], number)?;
        bot.laid = <[f64; 2]>::try_from(laid).ok()?;
        bot.apart = list(&kept["apart"], pair)?.into_iter().collect();
        let month = |value: &Value| u32::try_from(value.as_u64()?).ok();
        bot.searched = pairs(&kept["searched"], pair, month)?;
        bot.made_room = pairs(&kept["made_room"], whole, month)?;
        bot.dear = pairs(&kept["dear"], pair, number)?;
        bot.short = pairs(&kept["short"], pair, whole)?;
        bot.let_lay = (
            maybe(&kept["let_lay"][0], whole)?,
            whole(&kept["let_lay"][1])?,
        );
        bot.waits = list(&kept["waits"], |one| {
            Some((month(&one[0])?, place(&one[1])?))
        })?;
        bot.lands = list(&kept["lands"], whole)?;
        bot.held = list(&kept["held"], Value::as_bool)?;
        bot.hurries = kept["hurries"].as_bool()?;
        bot.came = pairs(&kept["came"], whole, |all| list(all, number))?;
        bot.seen = <[u64; 2]>::try_from(list(&kept["seen"], Value::as_u64)?).ok()?;
        bot.stood_at = number(&kept["stood_at"])?;
        let works = works(&bot.session);
        let built = list(&kept["works"], |one| {
            let cargo = one[1].as_str()?.to_string();
            Some((find(&works, &one[0]), cargo, one[2].as_u64()?))
        })?;
        let there = built.into_iter();
        let there = there.filter_map(|(id, cargo, since)| Some((id?, cargo, since)));
        bot.works = there.collect();
        bot.full = list(&kept["full"], whole)?.into_iter().collect();
        let territory = |value: &Value| i32::try_from(value.as_i64()?).ok();
        bot.kept = pairs(&kept["kept"], whole, territory)?;
        let services = services(&bot.session);
        let thing = |one: &Value| -> Option<Option<Thing>> {
            if let Some(middle) = one["piece"].as_array() {
                let [x, z] = middle.as_slice() else {
                    return None;
                };
                return Some(Some(Thing::Piece([x.as_i64()?, z.as_i64()?])));
            }
            if !one["station"].is_null() {
                return Some(find(&stations, &one["station"]).map(Thing::Station));
            }
            Some(find(&services, &one["service"]).map(Thing::Service))
        };
        let idle = list(&kept["idle"], |all| {
            Some(list(all, thing)?.into_iter().flatten().collect())
        })?;
        bot.idle = <[BTreeSet<Thing>; 2]>::try_from(idle).ok()?;
        let sum = |one: &Value| {
            let cargo = one[0].as_str()?.to_string();
            Some((cargo, (number(&one[1])?, number(&one[2])?)))
        };
        bot.goods = list(&kept["goods"], sum)?.into_iter().collect();
        // Another session counts its trips from the beginning.
        let trips = kept["trips"].as_u64()?;
        let last = bot.receipts().last().map_or(0, |one| one.trip);
        bot.trips_seen = if last >= trips { trips } else { 0 };
        Some(bot)
    }
}

fn pairs<K: Ord, V>(
    value: &Value,
    key: impl Fn(&Value) -> Option<K>,
    of: impl Fn(&Value) -> Option<V>,
) -> Option<BTreeMap<K, V>> {
    let all = list(value, |one| Some((key(&one[0])?, of(&one[1])?)))?;
    Some(all.into_iter().collect())
}

/// The trains it looked after that are still there, in the order it had them. Trains keep their
/// order in a save, and one that crashed is missing in it: the two lists are laid beside each
/// other so that as many as can be are the same.
fn trains(session: &Session, fleet: &Value, kept: &Value) -> Option<Vec<Service>> {
    let (fleet, kept) = (fleet.as_array()?, kept.as_array()?);
    let looks = look(session);
    let alike = |one: &Value, look: &(usize, String, Vec<WorldPoint>)| {
        let stops = list(&one["stops"], place).unwrap_or_default();
        let near = |(a, b): (&WorldPoint, &WorldPoint)| distance(*a, *b) <= SAME;
        one["locomotive"] == look.1.as_str()
            && stops.len() == look.2.len()
            && stops.iter().zip(&look.2).all(near)
    };
    // How many of the trains from one on and from the other on can be the same.
    let mut most = vec![vec![0usize; looks.len() + 1]; fleet.len() + 1];
    for a in (0..fleet.len()).rev() {
        for b in (0..looks.len()).rev() {
            let both = match alike(&fleet[a], &looks[b]) {
                true => most[a + 1][b + 1] + 1,
                false => 0,
            };
            most[a][b] = both.max(most[a + 1][b]).max(most[a][b + 1]);
        }
    }
    let mut found: BTreeMap<usize, usize> = BTreeMap::new();
    let (mut a, mut b) = (0, 0);
    while a < fleet.len() && b < looks.len() {
        let same = alike(&fleet[a], &looks[b]) && most[a][b] == most[a + 1][b + 1] + 1;
        if same {
            found.insert(a, looks[b].0);
            (a, b) = (a + 1, b + 1);
        } else if most[a + 1][b] >= most[a][b + 1] {
            a += 1;
        } else {
            b += 1;
        }
    }
    let mut all = Vec::new();
    for one in kept {
        let Some(train) = found.get(&whole(&one["train"])?) else {
            continue;
        };
        let line = |one: &Value| Some((one[0].as_u64()?, number(&one[1])?, number(&one[2])?));
        all.push(Service {
            train: *train,
            ends: pair(&one["ends"])?,
            since: one["since"].as_u64()?,
            earned: list(&one["earned"], |one| {
                Some((one[0].as_u64()?, number(&one[1])?))
            })?,
            account: list(&one["account"], line)?,
            stood: (number(&one["stood"][0])?, number(&one["stood"][1])?),
            moved: one["moved"].as_bool()?,
            hoped: number(&one["hoped"])?,
            asked: maybe(&one["asked"], |one| {
                Some((one[0].as_str()?.to_string(), number(&one[1])?))
            })?,
        });
    }
    Some(all)
}
