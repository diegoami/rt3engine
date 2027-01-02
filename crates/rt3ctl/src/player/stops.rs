//! Stations at industry by the bot's own track, by one declared rule
//! (`docs/evidence/bot-works-v1.md`):
//!
//! - Twice a year it looks at every industry within nine cells of its own track that no station
//!   of its own reaches. Where a small station fits on that track and reaches it, it is a place
//!   like a town: the bot sees what lies there and what a load is worth, as if it had built it.
//! - A train between it and a station of the same railway is reckoned as one between two towns
//!   is. It has to carry what the industry makes to where it is dearer, or what it takes in from
//!   where that is cheaper.
//! - What the train brings, less the upkeep of the station, has to be 12 % a year of what both
//!   cost, and to come back in time, as with a line; and no line may be worth more.
//! - Of two that bring about as much, within a tenth, it takes the industry it owns.

use std::collections::{BTreeMap, BTreeSet};

use engine::session::{BuiltStation, IndustryView, Session, SessionOrder, StationSize};
use engine::track::{distance, nearest_on_segment, WorldPoint, TERRAIN_CELL_UNITS};
use serde_json::{json, Value};

use super::kept::{at, exact, list, number, place, whole};
use super::Area;
use super::{lots, together, Plan, Player, Town};

/// *Declared*: so far from its track an industry may lie.
const BY_THE_TRACK: f64 = 9.0 * TERRAIN_CELL_UNITS;
/// The part of its price a stop should bring in a year: what a new line should.
const WORTH_A_YEAR: f64 = 0.12;
/// So much more an industry of its own counts.
const OWN: f64 = 1.1;
/// The months in which it looks.
const EVERY: u32 = 6;
/// So long what a stop brings is written down, in ticks: two years.
const TOLD: u64 = 720;

/// A station that could stand at an industry, and the train that would run from there.
#[derive(Debug, Clone)]
pub(super) struct Stop {
    order: SessionOrder,
    pub(super) at: WorldPoint,
    pub(super) works: usize,
    pub(super) name: String,
    owned: bool,
    /// The station at the other end of the train's way, and the plan of that train. Its first end
    /// or its second is the stop.
    pub(super) plan: Plan,
    /// What station and train cost, and what is left of a year.
    pub(super) cost: f64,
    pub(super) net: f64,
    pub(super) cargo: String,
    pub(super) out: bool,
    /// The loads of it that lie there and come in a year, and what one gains.
    lies: f64,
    a_year: f64,
    gain: f64,
}

impl Stop {
    /// As it was weighed, to be written down in the middle of a month.
    pub(super) fn keep(&self) -> Value {
        let SessionOrder::BuildStationOnTrack {
            path,
            at: by,
            flipped,
            ..
        } = &self.order
        else {
            unreachable!("a stop stands on track");
        };
        let plan = &self.plan;
        let sums = [plan.cost, plan.net, plan.gross, plan.loads, plan.price];
        let own = [self.cost, self.net, self.lies, self.a_year, self.gain];
        json!({
            "path": path, "by": at(*by), "flipped": flipped,
            "at": at(self.at), "works": self.works, "name": self.name, "owned": self.owned,
            "ends": plan.ends, "joined": plan.joined, "engine": plan.engine, "cars": plan.cars,
            "plan": sums.map(exact), "sums": own.map(exact),
            "cargo": self.cargo, "out": self.out,
        })
    }

    pub(super) fn again(kept: &Value) -> Option<Stop> {
        let sums = |of: &Value| {
            let all = list(of, number)?;
            <[f64; 5]>::try_from(all).ok()
        };
        let [cost, net, gross, loads, price] = sums(&kept["plan"])?;
        let plan = Plan {
            ends: [whole(&kept["ends"][0])?, whole(&kept["ends"][1])?],
            cost,
            net,
            gross,
            loads,
            joined: kept["joined"].as_bool()?,
            engine: whole(&kept["engine"])?,
            cars: whole(&kept["cars"])?,
            price,
        };
        let [cost, net, lies, a_year, gain] = sums(&kept["sums"])?;
        Some(Stop {
            order: SessionOrder::BuildStationOnTrack {
                path: whole(&kept["path"])?,
                at: place(&kept["by"])?,
                flipped: kept["flipped"].as_bool()?,
                size: StationSize::Small,
            },
            at: place(&kept["at"])?,
            works: whole(&kept["works"])?,
            name: kept["name"].as_str()?.to_string(),
            owned: kept["owned"].as_bool()?,
            plan,
            cost,
            net,
            cargo: kept["cargo"].as_str()?.to_string(),
            out: kept["out"].as_bool()?,
            lies,
            a_year,
            gain,
        })
    }

    fn rate(&self) -> f64 {
        self.net / self.cost
    }
}

/// What a stop brought, for the record.
#[derive(Debug, Clone)]
pub(super) struct Told {
    town: usize,
    name: String,
    since: u64,
    cost: f64,
    brought: f64,
    /// What its train should have left in a year, its cargo and whether that comes from there.
    promised: f64,
    cargo: String,
    out: bool,
    /// The loads of that cargo that should have come in a year, and those that were hauled.
    loads: [f64; 2],
    station: Option<usize>,
}

/// What passes its stations that industry in their reach makes or takes in.
#[derive(Debug, Clone, Default)]
pub(super) struct Haul {
    /// When the lists were made: the year, and how many stations there were.
    of: (i32, usize),
    /// By a station, what is made in its reach and what is taken in.
    lists: BTreeMap<usize, [BTreeSet<String>; 2]>,
    /// What had left it and come to it of each cargo when that was counted last.
    seen: BTreeMap<(usize, String), [f64; 2]>,
    /// The loads since the beginning, that left works and that came to some.
    pub(super) loads: [f64; 2],
}

fn reaches(s: &Session, station: WorldPoint, size: StationSize, at: WorldPoint) -> bool {
    let reach = s.station_reach(station, size);
    reach.is_some_and(|reach| distance(reach.middle, at) <= reach.radius)
}

impl Player {
    /// Builds the station at an industry by its track that is worth most, and sends a train
    /// there, if none of its lines is worth more: `line` is the best one's return. `most` may be
    /// spent, and `least` is what the train brought that has to go for a new one.
    pub(super) fn stop_at_works(
        &mut self,
        line: f64,
        most: f64,
        left: f64,
        least: Option<f64>,
    ) -> bool {
        let bars = self.session.build_bars();
        if !self.stops_at_works || bars.stations || bars.trains || self.leaves(Area::Lines) {
            return false;
        }
        let month = self.month();
        if month % EVERY != EVERY / 2 {
            return false;
        }
        if self.stops.0 != Some(month) {
            self.stops = (Some(month), self.find_stops());
        }
        let good = |bot: &Player, one: &Stop| {
            bot.is_good_stop(one, most, left, least) && one.rate() >= line.max(WORTH_A_YEAR)
        };
        let worth = |one: &Stop| one.rate() * if one.owned { OWN } else { 1.0 };
        while let Some(best) = (0..self.stops.1.len())
            .filter(|nth| good(self, &self.stops.1[*nth]))
            .max_by(|a, b| worth(&self.stops.1[*a]).total_cmp(&worth(&self.stops.1[*b])))
        {
            let stop = self.stops.1.remove(best);
            if self.build_stop(&stop) {
                // The next is another industry's; what this one reaches is served.
                let session = &self.session;
                let served = |one: &Stop| {
                    let works = session.industry(one.works);
                    works
                        .is_none_or(|works| reaches(session, stop.at, StationSize::Small, works.at))
                };
                self.stops.1.retain(|one| !served(one));
                return true;
            }
        }
        false
    }

    /// Whether a station of its own reaches a place.
    pub(super) fn station_reaches(&self, one: &BuiltStation, at: WorldPoint) -> bool {
        let size = StationSize::ALL[one.size.min(StationSize::ALL.len() - 1)];
        reaches(&self.session, one.at, size, at)
    }

    fn is_good_stop(&self, one: &Stop, most: f64, left: f64, least: Option<f64>) -> bool {
        let back = one.net * (left - 0.5) * 0.5 > one.cost;
        let better = least.is_none_or(|least| one.net > 2.5 * least);
        let refused = self.beside.refused.place(one.at);
        one.cost <= most && back && better && !refused && one.rate() >= WORTH_A_YEAR
    }

    /// Those that it weighed this month and that are worth it, whether a line is worth more or not.
    pub(super) fn good_stops(&self, most: f64, left: f64, least: Option<f64>) -> Vec<Stop> {
        let now = self.stops.0 == Some(self.month());
        let stops = self.stops.1.iter().filter(|_| now);
        let good = stops.filter(|one| self.is_good_stop(one, most, left, least));
        good.cloned().collect()
    }

    /// The same stop with the train that somebody wants for it.
    pub(super) fn weigh_again(&mut self, stop: &Stop) -> Option<Stop> {
        let works = self.session.industry(stop.works)?;
        self.look_at_rows();
        self.weigh_stop(&works, stop.order.clone(), stop.at)
    }

    /// Builds one of them, whichever somebody chose.
    pub(super) fn take_stop(&mut self, stop: &Stop) -> bool {
        self.stops.1.retain(|one| one.works != stop.works);
        self.build_stop(stop)
    }

    /// Every industry by its track that a station there would be worth.
    fn find_stops(&mut self) -> Vec<Stop> {
        let stations: Vec<(WorldPoint, StationSize)> = (self.session.built_stations().iter())
            .map(|one| {
                (
                    one.at,
                    StationSize::ALL[one.size.min(StationSize::ALL.len() - 1)],
                )
            })
            .collect();
        if stations.len() < 2 {
            return Vec::new();
        }
        let rights = self.session.rights();
        let open = |at| rights.is_none_or(|rights| rights.lacking(at).is_none());
        let unreached = |one: &IndustryView| {
            let near =
                |(at, _): &&(WorldPoint, StationSize)| distance(*at, one.at) < 2.0 * BY_THE_TRACK;
            let mut near = stations.iter().filter(near);
            !near.any(|(at, size)| reaches(&self.session, *at, *size, one.at))
        };
        let all = self.session.industries().into_iter();
        let all = all.filter(|one| one.price.is_some() || one.owned.is_some());
        let all: Vec<IndustryView> = all.filter(|one| open(one.at) && unreached(one)).collect();
        let places = all.into_iter().filter_map(|one| {
            let (order, at) = self.place_by_the_track(&one)?;
            Some((one, order, at))
        });
        let places: Vec<(IndustryView, SessionOrder, WorldPoint)> = places.collect();
        let weighed = places.into_iter();
        weighed
            .filter_map(|(one, order, at)| self.weigh_stop(&one, order, at))
            .collect()
    }

    /// The order for a small station on its own track that reaches an industry, as near to it as
    /// can be, and where that stands.
    fn place_by_the_track(&self, works: &IndustryView) -> Option<(SessionOrder, WorldPoint)> {
        let mut spots: Vec<(f64, usize, WorldPoint)> = Vec::new();
        for (path, points) in self.session.network().paths().iter().enumerate() {
            for leg in points.windows(2) {
                let near = distance(nearest_on_segment(works.at, leg[0], leg[1]), works.at);
                let long = distance(leg[0], leg[1]);
                if near >= BY_THE_TRACK || long == 0.0 {
                    continue;
                }
                let count = (long / TERRAIN_CELL_UNITS).ceil() as usize;
                for nth in 0..count {
                    let part = (nth as f64 + 0.5) / count as f64;
                    let at = [0, 1].map(|axis| leg[0][axis] + (leg[1][axis] - leg[0][axis]) * part);
                    let away = distance(at, works.at);
                    if away < BY_THE_TRACK {
                        spots.push((away, path, at));
                    }
                }
            }
        }
        spots.sort_by(|a, b| a.0.total_cmp(&b.0));
        spots.into_iter().find_map(|(_, path, at)| {
            [false, true].into_iter().find_map(|flipped| {
                let (centre, _) = self
                    .session
                    .check_station_on_track(path, at, flipped)
                    .ok()?;
                let size = StationSize::Small;
                let order = SessionOrder::BuildStationOnTrack {
                    path,
                    at,
                    flipped,
                    size,
                };
                let fits =
                    reaches(&self.session, centre, size, works.at) && !self.shuns.place(centre);
                fits.then_some((order, centre))
            })
        })
    }

    /// What a stop would bring with the best train of its railway: the station is tried on a copy
    /// of the game, on which no day passes, as somebody builds one to look and takes it back.
    fn weigh_stop(
        &mut self,
        works: &IndustryView,
        order: SessionOrder,
        at: WorldPoint,
    ) -> Option<Stop> {
        let mut tried = self.session.clone();
        tried.apply(order.clone()).ok()?;
        let price = self.session.station_price(StationSize::Small)?;
        let kept = std::mem::replace(&mut self.session, tried);
        let name = self.name_of(works);
        let new = self.add_stop(name.clone(), at, works.works);
        // Those who travel from there are taken by the stations near by as well.
        self.goods_alone = self.knows_makers;
        let made = self.towns[new].made.clone();
        let chains = self.chains();
        type Found = (Plan, (f64, String, [f64; 3]), bool);
        let mut best: Option<Found> = None;
        for other in 0..new {
            let ends = [other, new];
            let away = distance(self.towns[other].at, at);
            if chains[other].is_none()
                || chains[other] != chains[new]
                || !(1_000.0..15_000.0).contains(&away)
                || self.takes_away(ends)
            {
                continue;
            }
            let [here, there] = [new, other].map(|town| &self.towns[town].goods);
            let gains = |from, to, names: &BTreeSet<&String>, made: &[(String, f64)]| {
                let all = lots(from, to).into_iter().map(|mut lot| {
                    let known = made.iter().find(|one| one.0 == lot.cargo);
                    lot.made = known.map_or(0.0, |one| one.1);
                    // For a train that calls once a month: what is told of it, no more.
                    lot.a_year = lot.comes(12.0);
                    lot
                });
                let all = all.filter(|lot| names.iter().any(|name| *name == lot.cargo));
                let best = all.max_by(|a, b| (a.gain * a.a_year).total_cmp(&(b.gain * b.a_year)));
                best.map(|lot| {
                    let what = [lot.loads, lot.a_year, lot.gain];
                    (lot.gain * lot.a_year, lot.cargo.to_string(), what)
                })
            };
            let made = gains(here, there, &works.trade.makes.iter().collect(), &made);
            let taken = gains(
                there,
                here,
                &works.trade.ways.iter().flatten().collect(),
                &self.towns[other].made,
            );
            let (cargo, out) = match (made, taken) {
                (Some(a), Some(b)) if a.0 >= b.0 => (a, true),
                (_, Some(b)) => (b, false),
                (Some(a), None) => (a, true),
                (None, None) => continue,
            };
            let plan = self.plan(ends, &chains, None);
            if best.as_ref().is_none_or(|(most, ..)| plan.net > most.net) {
                best = Some((plan, cargo, out));
            }
        }
        self.goods_alone = false;
        self.session = kept;
        self.take_stop_off(new);
        let (plan, (_, cargo, [lies, a_year, gain]), out) = best?;
        let upkeep = self
            .session
            .prices()
            .map_or(0.0, |prices| prices.upkeep_per_year);
        Some(Stop {
            order,
            at,
            works: works.works,
            name,
            owned: works.owned.is_some(),
            plan,
            cost: price + plan.price,
            net: plan.net - price * upkeep,
            cargo,
            out,
            lies,
            a_year,
            gain,
        })
    }

    fn build_stop(&mut self, stop: &Stop) -> bool {
        self.try_from_here();
        if self.order(stop.order.clone()).is_err() {
            return false;
        }
        let new = self.add_stop(stop.name.clone(), stop.at, stop.works);
        if stop.plan.ends[1] != new || !self.run_the_first(&stop.plan) {
            // The station goes with the train that is not to be had. A train that was bought and
            // finds no way is sent elsewhere like any other.
            if !self.services.iter().any(|one| one.ends.contains(&new)) {
                self.take_stop_off(new);
                self.undo();
            }
            return false;
        }
        let whose = if stop.owned { "our" } else { "the" };
        self.note(format!(
            "a station by our own line, at {whose} {}, ${:.0}K with its train",
            stop.name,
            stop.cost / 1_000.0
        ));
        let other = self.towns[stop.plan.ends[0]].name.clone();
        let cargo = stop.cargo.to_lowercase();
        self.note(match stop.out {
            true => format!("brings {cargo} from {whose} {} to {other}", stop.name),
            false => format!("brings {cargo} from {other} to {whose} {}", stop.name),
        });
        self.beside.did = Some(together::Deed::Stop(stop.clone()));
        self.told_stops.push(Told {
            town: new,
            name: stop.name.clone(),
            since: self.now(),
            cost: stop.cost,
            brought: 0.0,
            promised: stop.plan.net,
            cargo: stop.cargo.clone(),
            out: stop.out,
            loads: [stop.a_year, 0.0],
            station: self.towns[new].station,
        });
        if self.trace {
            self.decisions.push(json!({"stop": stop.name, "cargo": stop.cargo, "lies": stop.lies, "a_year": stop.a_year, "gain": stop.gain, "promised": stop.plan.net}));
        }
        true
    }

    /// *cattle ranch near Omaha*.
    fn name_of(&self, works: &IndustryView) -> String {
        let towns = self.towns.iter().filter(|town| town.works.is_none());
        let near =
            towns.min_by(|a, b| distance(a.at, works.at).total_cmp(&distance(b.at, works.at)));
        let near = near.map_or(String::new(), |town| format!(" near {}", town.name));
        format!("{}{near}", works.label.to_lowercase())
    }

    /// Takes the station that was built last into the places it knows: its number among them.
    fn add_stop(&mut self, name: String, at: WorldPoint, works: usize) -> usize {
        let new = self.towns.len();
        let id = self
            .session
            .built_stations()
            .last()
            .expect("it was built")
            .id;
        self.towns.push(Town {
            name,
            at,
            goods: Vec::new(),
            travellers: Vec::new(),
            station: Some(id),
            shut: false,
            closed: None,
            works: Some(works),
            made: Vec::new(),
        });
        if let Some(sight) = &mut self.sight {
            sight.houses.push(0.0);
        }
        // The land its track lies on.
        let chains = self.chains();
        let mate = (0..new).find(|one| chains[*one].is_some() && chains[*one] == chains[new]);
        let land = mate.and_then(|mate| self.lands.get(mate).copied());
        self.lands.push(land.unwrap_or_default());
        self.read_lists(new, id);
        new
    }

    /// Takes the last of the places it knows off again, and all that was reckoned for it.
    fn take_stop_off(&mut self, new: usize) {
        self.towns.truncate(new);
        self.lands.truncate(new);
        if let Some(sight) = &mut self.sight {
            sight.houses.truncate(new);
        }
        self.lies
            .borrow_mut()
            .retain(|ends, _| !ends.contains(&new));
        self.wires
            .borrow_mut()
            .retain(|ends, _| !ends.contains(&new));
        self.rows
            .borrow_mut()
            .lines
            .retain(|ends, _| !ends.contains(&new));
        self.runs
            .borrow_mut()
            .retain(|trip, _| !trip.0.contains(&new));
    }

    /// Writes down what came in for a train and was paid for it, where it calls at a stop that is
    /// not yet two years old.
    pub(super) fn tell_of_stops(&mut self, ends: [usize; 2], brought: f64) {
        let now = self.now();
        let told = self.told_stops.iter_mut();
        for one in told.filter(|one| ends.contains(&one.town) && now <= one.since + TOLD) {
            one.brought += brought;
        }
    }

    /// Counts what its trains hauled since the last time that industry in reach of either end
    /// made or takes in. A trip's receipt is of the whole round and tells no end.
    pub(super) fn count_works_loads(&mut self) {
        let of = (self.year(), self.session.built_stations().len());
        if self.haul.of != of {
            self.haul.of = of;
            self.haul.lists.clear();
            let all = self.session.industries();
            for station in self.session.built_stations() {
                let size = StationSize::ALL[station.size.min(StationSize::ALL.len() - 1)];
                let Some(reach) = self.session.station_reach(station.at, size) else {
                    continue;
                };
                let lists = self.haul.lists.entry(station.id).or_default();
                for one in &all {
                    if distance(reach.middle, one.at) <= reach.radius {
                        lists[0].extend(one.trade.makes.iter().cloned());
                        lists[1].extend(one.trade.ways.iter().flatten().cloned());
                    }
                }
            }
        }
        let now = self.now();
        for station in self.session.built_stations() {
            for (cargo, loads) in self.session.hauls(station.id) {
                let key = (station.id, cargo);
                let before = self.haul.seen.get(&key).copied().unwrap_or_default();
                if before == loads {
                    continue;
                }
                let lists = self.haul.lists.get(&station.id);
                for side in [0, 1] {
                    let new = loads[side] - before[side];
                    if lists.is_some_and(|lists| lists[side].contains(&key.1)) {
                        self.haul.loads[side] += new;
                    }
                    let own = |one: &&mut Told| {
                        now <= one.since + TOLD
                            && one.station == Some(station.id)
                            && one.cargo == key.1
                            && usize::from(!one.out) == side
                    };
                    for one in self.told_stops.iter_mut().filter(own) {
                        one.loads[1] += new;
                    }
                }
                self.haul.seen.insert(key, loads);
            }
        }
    }

    /// Its stops, and the loads that its trains took from works and brought to some, for the
    /// record of a game.
    pub(super) fn record_of_stops(&self) -> Value {
        let now = self.now();
        let stops = self.told_stops.iter().map(|one| {
            json!({
                "at": one.name,
                "month": one.since / 30,
                "cost": one.cost.round(),
                "two_full_years": now >= one.since + TOLD,
                "brought": one.brought.round(),
                "promised_a_year": one.promised.round(),
                "cargo": one.cargo,
                "out": one.out,
                "loads_a_year_promised": (one.loads[0] * 10.0).round() / 10.0,
                "loads": (one.loads[1] * 10.0).round() / 10.0,
            })
        });
        let [out, into] = self.haul.loads.map(|loads| (loads * 10.0).round() / 10.0);
        json!({
            "stops": stops.collect::<Vec<_>>(),
            "first_line": self.record_of_first_line(),
            "lines": self.record_of_lines(),
            "loads_from_works": out,
            "loads_to_works": into,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::player::{controlled_with_objectives, Options, Planning, Style};
    use crate::session_cmd::new_map_session;
    use engine::session::Session;
    use rt3_kit::events::kind::Period;
    use serde_json::Value;

    /// *Ireland* 441: stations at industry by its own track, each with a train, and the same
    /// game where the bot is made anew from its memory each month, though a ranch closes.
    #[test]
    fn stations_stand_at_industry_by_its_own_track() {
        let Some(root) = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from) else {
            eprintln!("RT3_HOME unset; skipping");
            return;
        };
        let start = new_map_session(&root, "Ireland", 1_200, 441, true).unwrap();
        let play = |anew: bool, how: Planning| {
            let mut months = 0;
            let mut told = |_: &Session, _: &[Value]| {
                months += 1;
                months < 200
            };
            let options = Options {
                anew,
                told: Some(&mut told),
                ..Options::default()
            };
            let (start, style) = (start.clone(), Style::default());
            controlled_with_objectives(start, "Ireland", 441, &style, options, how, None).unwrap()
        };
        let [first, again] = [false, true].map(|anew| play(anew, Planning::ObjectiveOf(12)));
        let stops = first.stops["stops"].as_array().unwrap().len();
        assert!(stops > 2, "{stops}");
        let told = |play: &crate::player::Play, words: &str| {
            play.diary
                .iter()
                .filter(|line| line.contains(words))
                .count()
        };
        assert_eq!(told(&first, "a station by our own line, at"), stops);
        assert_eq!(told(&first, ": brings "), stops);
        assert_eq!(first.session.state_digest(), again.session.state_digest());
        // What its stations sent and got is all that its trains hauled, and most of what a stop
        // is told to have sent left it on the way back of a round that began elsewhere.
        let game = &first.session;
        let all = game.hauled(None, Period::LifeToDate).unwrap();
        let ends = game
            .built_stations()
            .iter()
            .flat_map(|one| game.hauls(one.id));
        let [out, into] = ends.fold([0.0; 2], |sum, (_, one)| [sum[0] + one[0], sum[1] + one[1]]);
        assert!(all > 1_000.0, "{all}");
        assert!((out - all).abs() < 0.01 * all, "{out} left of {all}");
        assert!((into - all).abs() < 0.01 * all, "{into} came of {all}");
        let before = play(false, Planning::ObjectiveOf(11));
        assert!(before.stops["stops"].as_array().unwrap().is_empty());
    }
}
