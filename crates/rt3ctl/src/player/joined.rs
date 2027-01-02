//! Building as a person has to where the map binds the company's track together: one station
//! on open ground, and from then on every line begins at track of the company's own, and the
//! next station is put on the line that leads to it. Towns are looked at from afar, by the
//! preview of a station and the map of cargo, for none can be built to look and taken back.

use engine::laying::Laying;
use engine::session::{Look, Onto, SessionOrder, StationSize};
use engine::track::{distance, station_track, StationRefusal};

use super::places::Site;
use super::Player;
use crate::session_cmd::route_order;

impl Player {
    /// Whether it has track that new track must begin at.
    fn must_join(&self) -> bool {
        // To count the track is slow, and this is asked of every pair of towns.
        let owns =
            || !self.session.built_stations().is_empty() || self.session.track_pieces(None) > 0;
        self.binds && owns()
    }

    /// Whether a line between two towns can begin at track of its own, where it must.
    pub(super) fn joins_its_own(&self, ends: [usize; 2]) -> bool {
        ends.iter().any(|town| self.towns[*town].station.is_some()) || !self.must_join()
    }

    /// Whether the map lets it build what a line between two towns takes: track, and stations
    /// where there are none.
    pub(super) fn is_let_lay(&self, ends: [usize; 2]) -> bool {
        let bars = self.session.build_bars();
        let stand = ends.iter().all(|town| self.towns[*town].station.is_some());
        !bars.track && (!bars.stations || stand)
    }

    /// The hops of a way that are still to be laid.
    pub(super) fn hops(&self, way: &[usize], chains: &[Option<usize>]) -> Vec<[usize; 2]> {
        let pairs = way.windows(2).map(|pair| [pair[0], pair[1]]);
        pairs
            .filter(|pair| self.hop_cost(*pair, chains) > 0.0)
            .collect()
    }

    /// The hops of a line between two towns, with those that lead to it first where none of
    /// them joins track of its own and it must: to the end that is cheaper to come to.
    pub(super) fn led_from_its_own(
        &self,
        hops: Vec<[usize; 2]>,
        ends: [usize; 2],
        chains: &[Option<usize>],
    ) -> Vec<[usize; 2]> {
        if hops.is_empty() || hops.iter().any(|hop| self.joins_its_own(*hop)) {
            return hops;
        }
        let Some(own) = self.towns.iter().position(|town| town.station.is_some()) else {
            return hops;
        };
        let led_to = |end: usize| {
            let mut led = self.hops(&self.way(own, end)?, chains);
            match end == ends[0] {
                true => led.extend(&hops),
                false => led.extend(hops.iter().rev().map(|[a, b]| [*b, *a])),
            }
            Some((self.rest_of(&led, chains), led))
        };
        let ways = ends.into_iter().filter_map(led_to);
        let best = ways.min_by(|a, b| a.0.total_cmp(&b.0));
        best.map_or(hops.clone(), |(_, led)| led)
    }

    /// Looks at the goods and the houses of a town without building there. `false` where no
    /// station can stand.
    pub(super) fn look_from_afar(&mut self, town: usize) -> bool {
        let Some((at, _)) = self.site(town) else {
            return false;
        };
        let size = self.size_for(town, f64::INFINITY);
        self.towns[town].goods = self.session.goods_round(at, size);
        if self.knows_makers {
            self.towns[town].made = self.made_round(at, size, town);
        }
        let reach = self.session.station_reach(at, size);
        if let (Some(sight), Some(reach)) = (&mut self.sight, reach) {
            if sight.houses[town] == 0.0 {
                sight.houses[town] = reach.houses as f64;
            }
        }
        self.towns[town].travellers = self.travellers_by_the_map(town);
        true
    }

    /// [`Player::lay`] from track of its own: the first station of all on open ground, the
    /// line from there on, and the other station on the line.
    pub(super) fn lay_on(&mut self, ends: [usize; 2], most: f64) -> Option<f64> {
        let before = self.stands_for();
        let new = ends.map(|town| self.towns[town].station.is_none());
        let away = self.away(ends);
        let count = new.iter().filter(|new| **new).count();
        let spare = (most - away * self.track_per_unit(1.2)) / count.max(1) as f64;
        let mut built = 0;
        // Where it begins, and where it leads to.
        let (from, to) = match new {
            [true, false] => (ends[1], ends[0]),
            _ => (ends[0], ends[1]),
        };
        if new == [true, true] {
            if self.must_join() || !self.build_station(from, spare) {
                self.not_laid(ends, false, None);
                return None;
            }
            built += 1;
        }
        let site = match self.towns[to].station {
            Some(_) => None,
            None => self.site(to),
        };
        let (mut wanting, mut dear) = (false, None);
        let asked = self.stands_for();
        let laid = match (self.number(from), self.number(to), site) {
            (Some(from), Some(to), _) => {
                let order = match self.branches_off {
                    true => self.order_between(ends),
                    false => route_order(&self.session, from, to).ok(),
                };
                order.map(|order| self.order(order))
            }
            (Some(from), None, Some(site)) => {
                let order = match self.branches_off {
                    true => self.order_towards(ends, from, site),
                    false => self.towards(from, site),
                };
                order.map(|order| self.order(order))
            }
            _ => None,
        };
        if let Some(Err(super::Refusal::Track(engine::track::Refusal::NoTrackLeft { .. }))) = laid {
            wanting = true;
        }
        if matches!(laid, Some(Ok(()))) {
            built += 1;
            self.laid[0] += self.stands_for() - asked;
            self.laid[1] += away;
            let stands = match site {
                None => true,
                Some(site) => {
                    let size = self.size_for(to, spare);
                    let id = self.put_on_the_line(site, size);
                    built += usize::from(id.is_some());
                    if let Some(id) = id {
                        self.towns[to].station = Some(id);
                        self.read_lists(to, id);
                    }
                    id.is_some()
                }
            };
            let cost = self.stands_for() - before;
            if stands && cost <= most {
                self.with_line = built;
                return Some(cost);
            }
            dear = stands.then_some(cost);
        }
        for _ in 0..built {
            if !self.undo() {
                break;
            }
        }
        self.not_laid(ends, wanting, dear);
        None
    }

    /// The number of a town's station, from one.
    fn number(&self, town: usize) -> Option<usize> {
        let id = self.towns[town].station?;
        let stations = self.session.built_stations();
        Some(stations.iter().position(|one| one.id == id)? + 1)
    }

    /// Puts a station where a line was just led to for it, and gives its id.
    fn put_on_the_line(&mut self, (at, heading): Site, size: StationSize) -> Option<usize> {
        let path = self.session.network().paths().len().checked_sub(1)?;
        let [_, middle, _] = station_track(at, heading);
        // On the side it was looked at for, where that can be.
        let mut sides = [false, true];
        sides.sort_by_key(|flipped| {
            let there = self.session.check_station_on_track(path, middle, *flipped);
            there.map_or(f64::INFINITY, |(centre, _)| distance(centre, at)) as i64
        });
        for flipped in sides {
            let order = SessionOrder::BuildStationOnTrack {
                path,
                at: middle,
                flipped,
                size,
            };
            if self.order(order).is_ok() {
                return self.session.built_stations().last().map(|one| one.id);
            }
        }
        None
    }

    /// Lays a line from a station, by its number, into open country, with a station at its
    /// end.
    pub(super) fn lay_on_to_country(&mut self, from: usize, at: [f64; 2], most: f64) -> bool {
        let site = (at, 0.0);
        if !self.may_stand(at, 0.0) {
            return false;
        }
        self.try_from_here();
        let before = self.stands_for();
        let laid = self.towards(from, site).map(|order| self.order(order));
        if !matches!(laid, Some(Ok(()))) {
            return false;
        }
        let stands = self.put_on_the_line(site, StationSize::default()).is_some();
        let cost = self.stands_for() - before;
        if stands && cost <= most {
            self.note(format!(
                "laid track into the country, ${:.0}K",
                cost / 1_000.0
            ));
            return true;
        }
        for _ in 0..1 + usize::from(stands) {
            if !self.undo() {
                break;
            }
        }
        false
    }

    /// Whether a station could stand at a place on open ground, were it not for its track.
    pub(super) fn may_stand(&self, at: [f64; 2], heading: f64) -> bool {
        if self.shuns.place(at) {
            return false;
        }
        match self.session.check_trackside_station(at, heading) {
            Ok(()) => true,
            // The preview shows the place, whether it can be built now or not: the money and
            // the track that leads to it can come.
            Err(StationRefusal::MustJoin | StationRefusal::TooExpensive(_)) => self.binds,
            Err(_) => false,
        }
    }

    /// [`Player::towards`] for the line between two towns, from wherever on its own track that is
    /// worth most.
    fn order_towards(
        &self,
        ends: [usize; 2],
        from: usize,
        (at, heading): Site,
    ) -> Option<SessionOrder> {
        let [start, _, end] = station_track(at, heading);
        let from = self.session.built_stations().get(from.checked_sub(1)?)?.id;
        self.order_over_own(ends, from, Onto::Stretch([start, end]))
    }

    /// The line from a station, by its number, to a place for the next: over the whole
    /// stretch that a station there would bring along by itself.
    fn towards(&self, from: usize, (at, heading): Site) -> Option<SessionOrder> {
        let [start, _, end] = station_track(at, heading);
        let from = self.session.built_stations().get(from.checked_sub(1)?)?.id;
        let laying = Laying::default();
        let path = self
            .session
            .way_to_stretch(from, [start, end], laying, Look::Exact);
        Some(self.session.order_for(path.ok()?, laying))
    }
}
