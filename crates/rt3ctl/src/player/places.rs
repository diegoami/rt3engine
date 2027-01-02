//! Where a station of a town can stand. The nearest place that is free serves the town best,
//! but houses may shut it in, or let the line out only by a long way round. So several are
//! looked at, as somebody does with the preview, and the cheapest way decides.

use std::collections::BTreeMap;

use engine::laying::Laying;
use engine::session::{Building, Look, Session, SessionOrder, TakeDown, WayEnd};
use engine::track::{
    distance, station_track, StationRefusal, DRAWN_BASE, STATION_CATCHMENT, STATION_HALF_EXTENT,
    TERRAIN_CELL_UNITS,
};

use super::Area;
use super::Player;

/// A place for a station: where the building stands, and how it is turned.
pub(super) type Site = ([f64; 2], f64);

/// So many places of a town are looked at.
const PLACES: usize = 6;
/// So far apart, in world units, are the places that are looked at.
const GRID: f64 = 23.0;
/// So many times a line is tried.
const TRIES: usize = 3;

/// *Declared*: after so many months the whole map is searched again for a way between two towns.
const SEARCHED_AGAIN: u32 = 12;
/// Two places nearer than this, a cell of the ground, are one to a line that has to come there,
/// unless the station is turned otherwise.
const APART: f64 = TERRAIN_CELL_UNITS;
/// *Declared*: at a town that is full so many places are looked at for which houses would have
/// to go, those with the cheapest houses in the way first, and at most so many houses go.
const ROOMS: usize = 12;
const HOUSES: usize = 4;
/// *Declared*: and after so many months again, for the money can have come meanwhile.
const ROOM_AGAIN: u32 = 3;
/// A place that reaches fewer of the houses than this part of what the nearest does is none for
/// a line's sake.
const HOUSES_KEPT: f64 = 0.75;

/// A place for a station of a town, or one that stands: the number of the place, and where.
type Choice = (usize, Option<Site>);

impl Player {
    /// Where a station serves a town, if only it can stand there: the nearest first.
    fn around(&self, town: usize) -> impl Iterator<Item = Site> {
        let centre = self.towns[town].at;
        let step = GRID;
        let reach = (STATION_CATCHMENT / step) as i32;
        let mut points: Vec<[f64; 2]> = (-reach..=reach)
            .flat_map(|x| (-reach..=reach).map(move |z| [x, z]))
            .map(|[x, z]| {
                [
                    centre[0] + step * f64::from(x),
                    centre[1] + step * f64::from(z),
                ]
            })
            .filter(|at| distance(*at, centre) <= STATION_CATCHMENT)
            .collect();
        points.sort_by(|a, b| distance(*a, centre).total_cmp(&distance(*b, centre)));
        let turns = [0.0, std::f64::consts::FRAC_PI_2];
        points
            .into_iter()
            .flat_map(move |at| turns.map(|heading| (at, heading)))
    }

    /// The places where a station may stand and serves a town, the nearest first: at most
    /// `most` of them, and none that is hardly another than one before it.
    fn sites(&self, town: usize, most: usize) -> Vec<Site> {
        let mut found: Vec<Site> = Vec::new();
        for (at, heading) in self.around(town) {
            if found.len() >= most {
                break;
            }
            let near = |one: &Site| one.1 == heading && distance(one.0, at) < APART;
            if !found.iter().any(near) && self.may_stand(at, heading) {
                found.push((at, heading));
            }
        }
        found
    }

    /// The place for a town's station: the nearest, or the one whose turn it is.
    pub(super) fn site(&self, town: usize) -> Option<Site> {
        let nth = self.place.get(&town).copied().unwrap_or(0);
        self.sites(town, nth + 1).get(nth).copied()
    }

    /// The places to choose from for a town's end of a line: those that keep most of the houses,
    /// or the station that stands there.
    fn choices(&self, town: usize) -> Vec<Choice> {
        if self.towns[town].station.is_some() {
            return vec![(0, None)];
        }
        let size = self.size_for(town, f64::INFINITY);
        let houses = |site: &Site| {
            let reach = self.session.station_reach(site.0, size);
            reach.map_or(0.0, |reach| reach.houses as f64)
        };
        let sites = self.sites(town, PLACES);
        let least = sites.first().map_or(0.0, houses) * HOUSES_KEPT;
        let all = sites.into_iter().enumerate();
        all.filter(|(_, site)| houses(site) >= least)
            .map(|(nth, site)| (nth, Some(site)))
            .collect()
    }

    /// The places for the two ends of a line, the cheapest way first. Not every pair is looked
    /// at: the best place at the one end for the nearest at the other that has any way, and
    /// then the best at the other for that.
    fn cheapest(&self, ends: [usize; 2]) -> Vec<(f64, [usize; 2])> {
        let [first, second] = ends.map(|town| self.choices(town));
        let stations = ends.map(|town| self.towns[town].station);
        if self.looks_outward {
            return self.cheapest_outward(stations, [first, second]);
        }
        let priced = |pairs: Vec<[Choice; 2]>| prices(&self.session, stations, &pairs);
        let mut found: Vec<(f64, [usize; 2])> = Vec::new();
        for a in &first {
            found = priced(second.iter().map(|b| [*a, *b]).collect());
            if !found.is_empty() {
                break;
            }
        }
        let best = found.iter().min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some([had, other]) = best.map(|(_, pair)| *pair) {
            let there = second.iter().find(|one| one.0 == other);
            let others = first.iter().filter(|one| one.0 != had);
            let pairs = others.filter_map(|a| Some([*a, *there?]));
            found.extend(priced(pairs.collect()));
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        found
    }

    /// The same, looked for outward from one place to all of the other town at once.
    fn cheapest_outward(
        &self,
        stations: [Option<usize>; 2],
        [first, second]: [Vec<Choice>; 2],
    ) -> Vec<(f64, [usize; 2])> {
        let laying = Laying::default();
        let place = |station: Option<usize>, one: &Choice| match one.1 {
            None => station.map(WayEnd::Station),
            Some((at, heading)) => {
                let [a, _, b] = station_track(at, heading);
                Some(WayEnd::Stretch([a, b]))
            }
        };
        // What the ways from one place to those of the other town would cost.
        let prices = |from: Option<WayEnd>, to: Vec<(usize, Option<WayEnd>)>| {
            let to: Vec<(usize, WayEnd)> = to
                .into_iter()
                .filter_map(|(nth, one)| Some((nth, one?)))
                .collect();
            let places: Vec<WayEnd> = to.iter().map(|one| one.1).collect();
            let ways = from.map(|from| self.session.ways_to_places(from, &places, laying));
            let ways = to.into_iter().zip(ways.unwrap_or_default());
            let ways = ways.filter_map(|((nth, _), way)| {
                Some((self.session.track_cost_for(&way?.points, laying), nth))
            });
            ways.collect::<Vec<(f64, usize)>>()
        };
        if let ([_, _, ..], [b]) = (&first[..], &second[..]) {
            // From the one place to the many, and not from each of the many.
            let all = first.iter().map(|a| (a.0, place(stations[0], a))).collect();
            let all = prices(place(stations[1], b), all).into_iter();
            let mut found: Vec<_> = all.map(|(cost, a)| (cost, [a, b.0])).collect();
            found.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            return found;
        }
        let mut found: Vec<(f64, [usize; 2])> = Vec::new();
        for a in &first {
            let all = second
                .iter()
                .map(|b| (b.0, place(stations[1], b)))
                .collect();
            let all = prices(place(stations[0], a), all).into_iter();
            found = all.map(|(cost, b)| (cost, [a.0, b])).collect();
            if !found.is_empty() {
                break;
            }
        }
        let best = found.iter().min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some([had, other]) = best.map(|(_, pair)| *pair) {
            let others = first.iter().filter(|one| one.0 != had);
            let others = others.map(|a| (a.0, place(stations[0], a))).collect();
            let there = second.iter().find(|one| one.0 == other);
            let from = there.and_then(|one| place(stations[1], one));
            let all = prices(from, others).into_iter();
            found.extend(all.map(|(cost, a)| (cost, [a, other])));
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        found
    }

    /// Joins two towns by track, with stations where there are none. What it cost, or `None`,
    /// and then nothing is changed. `most` is all it may cost. Where houses stand in the way of
    /// track, the places are those that the cheapest way leads between.
    pub(super) fn lay(&mut self, ends: [usize; 2], most: f64) -> Option<f64> {
        self.short_of_money = false;
        self.before_houses = None;
        if self.leaves(Area::Lines) {
            return None;
        }
        self.try_from_here();
        if self
            .shuns
            .line(ends.map(|town| self.towns[town].name.as_str()))
        {
            return None;
        }
        // An event may have taken a station away since the line was planned.
        let there = self.session.built_stations();
        let lost = |town: &usize| {
            let own = self.towns[*town].station;
            own.is_some_and(|id| !there.iter().any(|one| one.id == id))
        };
        if !self.looks_further || ends.iter().any(lost) {
            return self.lay_once(ends, most);
        }
        // Houses are in the way there, and not water, or a right that it lacks.
        let shut = |site: Site| {
            let refused = self.session.check_trackside_station(site.0, site.1).err();
            matches!(refused, Some(StationRefusal::OverlapsBuilding { .. }))
        };
        let full = |town: &usize| {
            self.towns[*town].station.is_none()
                && self.sites(*town, 1).is_empty()
                && self.around(*town).any(shut)
        };
        let full: Vec<usize> = ends.into_iter().filter(full).collect();
        if full.is_empty() {
            return self.lay_the_cheapest(ends, most);
        }
        // As with the search of the whole map: once a month, and at a town once in a while.
        let month = self.month();
        let lately = |(town, when): (&usize, &u32)| {
            *when == month || (full.contains(town) && month < when + ROOM_AGAIN)
        };
        if self.made_room.iter().any(lately) {
            self.apart.insert(key_of(ends));
            return None;
        }
        self.made_room
            .extend(full.iter().map(|town| (*town, month)));
        self.lay_where_houses_go(ends, &full, most)
    }

    /// Joins two towns where houses have to go for the station of some, `full`. Houses that are
    /// gone do not come back, and what was built before cannot be taken back after them. So all
    /// is tried on a copy of the game, on which no day passes: it answers what somebody sees by
    /// pointing before they pay, whether there is a place, whether the line goes through and
    /// what both cost. Where the line cannot be laid the game is as it was.
    pub(super) fn lay_where_houses_go(
        &mut self,
        ends: [usize; 2],
        full: &[usize],
        most: f64,
    ) -> Option<f64> {
        let (kept, told) = (self.session.clone(), self.decisions.len());
        let mut left = most;
        let room = full.iter().all(|town| match self.make_room(*town, left) {
            Some(cost) => {
                left -= cost;
                true
            }
            None => false,
        });
        let cost = room.then(|| self.lay_the_cheapest(ends, left)).flatten();
        assert_eq!(self.session.tick(), kept.tick(), "no day passes on a copy");
        if cost.is_none() {
            self.session = kept;
            self.decisions.truncate(told);
            if !room {
                self.apart.insert(key_of(ends));
            }
        } else if self.leaves_nothing {
            self.before_houses = Some((std::rc::Rc::new(kept), told));
        }
        cost.map(|cost| cost + most - left)
    }

    /// Buys the houses that stand in the way of a station at a town that is full, as few
    /// dollars' worth as it takes, and takes them down. What they cost, or `None` where there
    /// is no such place for `most`; then some may be gone.
    fn make_room(&mut self, town: usize, most: f64) -> Option<f64> {
        // The house in the way at a place, and its price.
        let house = |session: &Session, (at, heading): Site| {
            let refused = session.check_trackside_station(at, heading).err()?;
            let StationRefusal::OverlapsBuilding { slot, .. } = refused else {
                return None;
            };
            let building = slot.checked_sub(DRAWN_BASE)?;
            let (kind, _) = session.building_ground(building)?;
            let what = TakeDown::Building(building);
            let (_, cost) = session.may_take_down(&what).ok()?;
            kind.starts_with("House").then_some((cost, building))
        };
        // What stands on a station's ground: none but houses, and their price together.
        let step = GRID / 3.0;
        let mut known: BTreeMap<[i64; 2], Option<Building>> = BTreeMap::new();
        let mut all = |(at, heading): Site| -> Option<f64> {
            let [long, wide] = STATION_HALF_EXTENT.map(|half| (half / step).ceil() as i32);
            let (sin, cos) = engine::exact::rounded::sin_cos(heading);
            let mut found = BTreeMap::new();
            for (x, z) in (-long..=long).flat_map(|x| (-wide..=wide).map(move |z| (x, z))) {
                let [x, z] = [x, z].map(|part| f64::from(part) * step);
                let point = [at[0] + x * cos - z * sin, at[1] + x * sin + z * cos];
                let cell = point.map(|part| (part * 4.0).round() as i64);
                let there = known.entry(cell);
                let there = there.or_insert_with(|| self.session.building_at(point));
                if let Some(one) = there {
                    let cost = one.cost.filter(|_| one.kind.starts_with("House"))?;
                    found.insert(one.building, cost);
                }
            }
            (found.len() <= HOUSES).then(|| found.values().sum())
        };
        let mut places: Vec<(f64, Site)> = Vec::new();
        for site in self.around(town) {
            if house(&self.session, site).is_some() {
                places.extend(all(site).map(|cost| (cost, site)));
            }
        }
        places.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut best: Option<(f64, Vec<usize>)> = None;
        for (_, site) in places.into_iter().take(ROOMS) {
            let mut tried = self.session.clone();
            let (mut spent, mut gone) = (0.0, Vec::new());
            let free = loop {
                if tried.check_trackside_station(site.0, site.1).is_ok() {
                    break true;
                }
                let Some((cost, building)) = house(&tried, site) else {
                    // The track that leads to it, and the money for it, come after.
                    break self.binds
                        && matches!(
                            tried.check_trackside_station(site.0, site.1),
                            Err(StationRefusal::MustJoin)
                        );
                };
                let less = best.as_ref().is_none_or(|(least, _)| spent + cost < *least);
                let order = SessionOrder::TakeDownBuilding { building };
                let able = gone.len() < HOUSES && spent + cost <= most && less;
                if !able || tried.apply(order).is_err() {
                    break false;
                }
                spent += cost;
                gone.push(building);
            };
            if free {
                best = Some((spent, gone));
            }
        }
        let (cost, gone) = best?;
        for building in gone {
            let order = SessionOrder::TakeDownBuilding { building };
            self.order(order).ok()?;
        }
        Some(cost)
    }

    /// Joins two towns between the places that the cheapest way leads between.
    fn lay_the_cheapest(&mut self, ends: [usize; 2], most: f64) -> Option<f64> {
        let key = key_of(ends);
        let month = self.month();
        // The whole map is searched in vain once a month at most, and for the same towns once a
        // year: that takes long.
        let vain = |bot: &Player| {
            let mut all = bot.searched.iter();
            all.any(|(towns, when)| {
                *when == month || (*towns == key && month < when + SEARCHED_AGAIN)
            })
        };
        let mut pairs = self.cheapest(ends);
        if pairs.is_empty() {
            // The look in haste gives up early: then the whole map is searched for a way
            // between the nearest places, which seldom finds one.
            if vain(self) {
                self.apart.insert(key);
                return None;
            }
            self.searched.insert(key, month);
            pairs.push((0.0, [0, 0]));
        }
        // One that is too dear even if the exact search finds a much cheaper way is remembered
        // until there is as much.
        let least = pairs[0].0 / Look::HASTE;
        if least > most {
            self.apart.insert(key);
            self.dear.insert(key, least);
            return None;
        }
        for (_, pair) in pairs.into_iter().take(TRIES) {
            self.place.extend(ends.into_iter().zip(pair));
            let cost = self.lay_once(ends, most);
            self.place.clear();
            if cost.is_some() {
                self.apart.remove(&key);
                return cost;
            }
            // The next place helps where a station is refused after all, and not where the
            // money is short, or the track that the map lets it lay.
            let dear = self.short_of_money || self.dear.contains_key(&key);
            if dear || !self.apart.contains(&key) {
                break;
            }
        }
        None
    }
}

/// Two towns as they are remembered, whichever comes first.
fn key_of([a, b]: [usize; 2]) -> [usize; 2] {
    [a.min(b), a.max(b)]
}

/// What the track of a line would cost between each two choices, those left out between which no
/// way leads. The ways are looked for at the same time, as many as the machine has cores, and
/// come back in the order they were asked for: who watches the bot need not wait for each.
fn prices(
    session: &Session,
    stations: [Option<usize>; 2],
    pairs: &[[Choice; 2]],
) -> Vec<(f64, [usize; 2])> {
    let price = |[a, b]: &[Choice; 2]| {
        let price = price_between(session, stations, [a.1, b.1])?;
        Some((price, [a.0, b.0]))
    };
    let cores = std::thread::available_parallelism().map_or(1, |count| count.get());
    let each = pairs.len().div_ceil(cores).max(1);
    if pairs.len() < 2 || cores < 2 {
        return pairs.iter().filter_map(price).collect();
    }
    std::thread::scope(|scope| {
        let parts = pairs.chunks(each);
        let parts: Vec<_> = parts
            .map(|part| scope.spawn(move || part.iter().map(price).collect::<Vec<_>>()))
            .collect();
        let done = parts.into_iter().map(|part| part.join().expect("a price"));
        done.flatten().flatten().collect()
    })
}

/// What the track between two places would cost, or from a station of its own to one; `None`
/// where no way leads.
fn price_between(
    session: &Session,
    stations: [Option<usize>; 2],
    sites: [Option<Site>; 2],
) -> Option<f64> {
    let laying = Laying::default();
    let stretch = |(at, heading): Site| {
        let [a, _, b] = station_track(at, heading);
        [a, b]
    };
    let [from, to] = stations;
    let path = match sites {
        [None, None] => session.way_between_by([from?, to?], laying, Look::Hasty),
        [None, Some(site)] => session.way_to_stretch(from?, stretch(site), laying, Look::Hasty),
        [Some(site), None] => session.way_to_stretch(to?, stretch(site), laying, Look::Hasty),
        [Some(a), Some(b)] => {
            session.way_between_stretches([a, b].map(stretch), laying, Look::Hasty)
        }
    };
    Some(session.track_cost_for(&path.ok()?.points, laying))
}
