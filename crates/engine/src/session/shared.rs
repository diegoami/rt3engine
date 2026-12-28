//! What hangs together where companies join each other's track (#711,
//! `docs/evidence/shared-track-v1.md`).

use std::borrow::Cow;

use super::fleet::{in_order, key, Fleet, Legs, Rails, Span};
use super::{BuiltStation, Session, BUILT_STATION_BASE};
use crate::services::Supply;
use crate::standing::{Building, Railway, Service};
use crate::track::shared::{beside, is_on};
use crate::track::{distance, ChainPoint, Join, Network, WorldPoint, TERRAIN_CELL_UNITS};

/// The rules by which track joins another company's, by their number in a game's boot.
pub const SHARED_TRACK_VERSION: u32 = 1;

/// All track of a map by what hangs together: two parts with one number do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Together {
    /// The number of each of the company's own chains.
    pub own: Vec<usize>,
    /// That of each line of each other railway, as [`Session::others`] has them.
    pub others: Vec<Vec<usize>>,
}

/// Whose stations a question about two cities is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Asked {
    Anybody,
    /// The one whose place it is.
    Own,
    Another(u32),
}

/// The line a building of a railway stands at and the point where trains stop. A building of
/// the map says it; one that its company put up since stands at the track beside it.
fn stands_on(railway: &Railway, building: &Building) -> Option<(usize, WorldPoint)> {
    if building.on.is_some() {
        return building.on;
    }
    let near = railway
        .lines
        .iter()
        .enumerate()
        .filter_map(|(index, line)| {
            let stop = beside(line, building.at, TERRAIN_CELL_UNITS)?;
            Some((distance(stop, building.at), index, stop))
        });
    let (_, line, stop) = near.min_by(|a, b| a.0.total_cmp(&b.0))?;
    Some((line, stop))
}

impl Session {
    /// Lets track join another company's, a boot input: before any order, in a game with
    /// other companies' railways, or `None`.
    pub fn with_shared_track(mut self) -> Option<Session> {
        if !self.orders.is_empty() || self.tick != 0 || self.fleet.is_none() {
            return None;
        }
        self.shared_track = true;
        self.boot_digest.take();
        Some(self)
    }

    /// Whether track may join another company's.
    pub fn shares_track(&self) -> bool {
        self.shared_track
    }

    /// Each of the company's stations that is on track, with the number of what it is on: two
    /// with one number are joined, where companies share track over anybody's line.
    pub fn station_parts(&self) -> Vec<(usize, usize)> {
        let places = self.station_places();
        let together = self.shared_track.then(|| self.together());
        let part = |chain: usize| together.as_ref().map_or(chain, |all| all.own[chain]);
        let parts = places.iter().map(|one| (one.station, part(one.chain)));
        parts.collect()
    }

    /// Every station a train of the company's can stop at, with the number of what it is on as
    /// [`Session::station_parts`] has it: its own, and then those of the companies its track
    /// joins.
    pub fn stops(&self) -> Vec<(usize, usize)> {
        let mut stops = self.station_parts();
        let theirs = self.stations_of_others();
        stops.extend(theirs.iter().map(|(_, station, part)| (station.id, *part)));
        stops
    }

    /// What of all track hangs together.
    pub fn together(&self) -> Together {
        let chains = self.chains();
        let others = self.others();
        let first: Vec<usize> = others
            .iter()
            .scan(chains.len(), |next, one| {
                let first = *next;
                *next += one.lines.len();
                Some(first)
            })
            .collect();
        let count = chains.len() + others.iter().map(|one| one.lines.len()).sum::<usize>();
        let mut root: Vec<usize> = (0..count).collect();
        let mut join = |a: usize, b: usize| {
            let (a, b) = (root[a], root[b]);
            for one in root.iter_mut().filter(|one| **one == a.max(b)) {
                *one = a.min(b);
            }
        };
        for (railway, first) in others.iter().zip(&first) {
            for (index, line) in railway.lines.iter().enumerate() {
                for onto in line.onto.into_iter().flatten() {
                    join(first + index, first + onto);
                }
                // One that goes on where another ends.
                let ends = |line: &crate::standing::Line| {
                    let points = line.points();
                    [points[0], points[points.len() - 1]]
                };
                for (other, before) in railway.lines[..index].iter().enumerate() {
                    if ends(line).iter().any(|at| ends(before).contains(at)) {
                        join(first + index, first + other);
                    }
                }
            }
        }
        for (path, joins) in self.network.joins().iter().enumerate() {
            let points = &self.network.paths()[path];
            for (end, named) in joins.iter().enumerate() {
                let Some(Join::Another { company }) = named else {
                    continue;
                };
                let vertex = if end == 0 { 0 } else { points.len() - 1 };
                let own = ChainPoint::Built { path, vertex };
                let own = chains
                    .iter()
                    .position(|chain| chain.position(own).is_some());
                let theirs = others.iter().position(|one| one.company == *company);
                let (Some(own), Some(theirs)) = (own, theirs) else {
                    continue;
                };
                let lines = &others[theirs].lines;
                if let Some(line) = lines.iter().position(|line| is_on(line, points[vertex])) {
                    join(own, first[theirs] + line);
                }
            }
        }
        let own = root[..chains.len()].to_vec();
        let lines = others.iter().zip(&first);
        let others = lines.map(|(one, first)| root[*first..first + one.lines.len()].to_vec());
        Together {
            own,
            others: others.collect(),
        }
    }

    /// Every station on track, with whose it is (`None` for the company's own) and the part
    /// of all track it hangs on.
    pub(super) fn all_stations(&self) -> Vec<(Option<u32>, &BuiltStation, usize)> {
        let together = self.together();
        let places = self.station_places();
        let own = self.stations.iter().filter_map(|station| {
            let place = places.iter().find(|place| place.station == station.id)?;
            Some((None, station, together.own[place.chain]))
        });
        let mut all: Vec<_> = own.collect();
        let rivals = self.rivals.iter().flat_map(|rivals| &rivals.all);
        for one in rivals {
            let railways = self.others().iter().zip(&together.others);
            let Some((railway, lines)) = railways.into_iter().find(|(r, _)| r.company == one.id)
            else {
                continue;
            };
            all.extend(one.seat.stations.iter().filter_map(|station| {
                let mut buildings = railway.buildings.iter();
                let building = buildings.find(|building| building.at == station.at)?;
                let (line, _) = stands_on(railway, building)?;
                Some((Some(one.id), station, *lines.get(line)?))
            }));
        }
        all
    }

    /// Whether a station of the one kind hangs together with another, of the other kind, over
    /// anybody's track (`0x004815d0`). Where a company is asked, both are its own.
    pub(super) fn joined_over_all(
        &self,
        asked: Asked,
        from: impl Fn(&BuiltStation) -> bool,
        to: impl Fn(&BuiltStation) -> bool,
    ) -> bool {
        let all = self.all_stations();
        let own = |owner: &Option<u32>| match asked {
            Asked::Anybody => true,
            Asked::Own => owner.is_none(),
            Asked::Another(company) => *owner == Some(company),
        };
        let parts = |of: &dyn Fn(&BuiltStation) -> bool| -> Vec<(usize, usize)> {
            let all = all.iter().filter(|(owner, one, _)| own(owner) && of(one));
            all.map(|(_, one, part)| (one.id, *part)).collect()
        };
        let to = parts(&to);
        let mut from = parts(&from).into_iter();
        from.any(|(a, part)| to.iter().any(|(b, other)| a != *b && part == *other))
    }

    /// The cities that a station of the company's (`None` for the player's) joins to some
    /// other city (`0x00420030`): there the station may be anybody's.
    pub(super) fn connected_over_all(&self, company: Option<u32>) -> Vec<String> {
        let all = self.all_stations();
        let joined = |city: &String| {
            let own = all
                .iter()
                .filter(|(owner, one, _)| *owner == company && one.serves.contains(city));
            own.into_iter().any(|(_, _, part)| {
                all.iter().any(|(_, far, other)| {
                    part == other && !far.serves.is_empty() && !far.serves.contains(city)
                })
            })
        };
        let cities = self.places.iter().map(|place| &place.name);
        cities.filter(|city| joined(city)).cloned().collect()
    }

    /// The network of the company's that has all track its own hangs together with by a joint,
    /// each joint a branch: over it its trains find their ways. `None` where there is no
    /// joint, and so in every game without them.
    pub(super) fn with_theirs(&self, network: &Network) -> Option<Network> {
        if !self.shared_track {
            return None;
        }
        let joints = |network: &Network| {
            let joins = network.joins().iter().flatten().flatten();
            let company = joins.filter_map(|join| match join {
                Join::Another { company } => Some(*company),
                _ => None,
            });
            company.min()
        };
        let mut all: Option<Network> = None;
        // Each round names one company less: what is merged is a branch.
        while let Some(company) = joints(all.as_ref().unwrap_or(network)) {
            let theirs = self.network_of(company)?;
            let own = all.as_ref().unwrap_or(network);
            all = Some(own.with(&theirs, company).network);
        }
        all
    }

    fn network_of(&self, company: u32) -> Option<Cow<'_, Network>> {
        let rivals = self.rivals.iter().flat_map(|rivals| &rivals.all);
        if let Some(one) = rivals.into_iter().find(|one| one.id == company) {
            return Some(Cow::Borrowed(&one.seat.network));
        }
        // One that only stands there.
        let railway = self.others().iter().find(|one| one.company == company)?;
        Some(Cow::Owned(Network::standing(railway.lines.clone(), &[])))
    }

    /// Does something with the rails the company's trains may run on, its own and those that
    /// a joint leads to.
    pub(super) fn over_all<T>(&self, work: impl FnOnce(&Rails) -> T) -> T {
        let all = self.with_theirs(&self.network);
        let Some(network) = &all else {
            return work(&self.rails());
        };
        // Their stations are stops like one's own, and whoever stops there pays nothing for it.
        let stations = self.stations.iter().chain(self.stations_of_hosts());
        let stations: Vec<BuiltStation> = stations.cloned().collect();
        work(&Rails {
            network,
            stations: &stations,
            ..self.rails()
        })
    }

    /// The stations of the companies whose track hangs together with the company's.
    pub(super) fn stations_of_hosts(&self) -> impl Iterator<Item = &BuiltStation> {
        let hosts = self.hosts();
        let rivals = self.rivals.iter().flat_map(|rivals| &rivals.all);
        let theirs = rivals.filter(move |one| hosts.contains(&one.id));
        theirs.flat_map(|one| &one.seat.stations)
    }

    /// The stations of others that trains of the company's can stop at, with the owner and the
    /// number of what they are on ([`Session::station_parts`]).
    pub fn stations_of_others(&self) -> Vec<(u32, &BuiltStation, usize)> {
        if self.hosts().is_empty() {
            return Vec::new();
        }
        let hosts = self.hosts();
        let all = self.all_stations();
        let own: Vec<usize> = (all.iter())
            .filter(|(owner, ..)| owner.is_none())
            .map(|(_, _, part)| *part)
            .collect();
        let theirs = all.into_iter().filter_map(|(owner, station, part)| {
            let owner = owner.filter(|owner| hosts.contains(owner))?;
            own.contains(&part).then_some((owner, station, part))
        });
        theirs.collect()
    }

    /// A station by its id, the company's or another's.
    pub fn any_station(&self, id: usize) -> Option<&BuiltStation> {
        let rivals = self.rivals.iter().flat_map(|rivals| &rivals.all);
        let theirs = rivals.flat_map(|one| &one.seat.stations);
        self.stations.iter().chain(theirs).find(|one| one.id == id)
    }

    /// The companies its joints lead to.
    fn hosts(&self) -> Vec<u32> {
        if !self.shared_track {
            return Vec::new();
        }
        let joins = self.network.joins().iter().flatten().flatten();
        let mut hosts: Vec<u32> = joins
            .filter_map(|join| match join {
                Join::Another { company } => Some(*company),
                _ => None,
            })
            .collect();
        hosts.sort_unstable();
        hosts.dedup();
        hosts
    }

    /// Where its joints to a company's track are.
    fn joints_to(&self, company: u32) -> Vec<WorldPoint> {
        let named = self.network.joins().iter().zip(self.network.paths());
        let at = named.flat_map(|(joins, points)| {
            let ends = [points[0], points[points.len() - 1]];
            let ends = joins.iter().zip(ends);
            ends.filter(|(join, _)| **join == Some(Join::Another { company }))
                .map(|(_, at)| at)
        });
        at.collect()
    }

    /// The stretches of the others' lines its joints lead to, as its own trains' ways have
    /// them.
    pub(super) fn legs_of_others(&self) -> Legs {
        let mut legs = Legs::default();
        for company in self.hosts() {
            let (Some(network), joints) = (self.network_of(company), self.joints_to(company))
            else {
                continue;
            };
            for line in network.paths() {
                let cut = cut_at(line, &joints);
                let keys: Vec<_> = cut.iter().map(|[x, z]| key(&[*x, *z, 0.0])).collect();
                for pair in keys.windows(2) {
                    legs.insert(in_order(pair[0], pair[1]), company);
                }
            }
        }
        legs
    }

    /// The line that the trains of the companies hold whose track it has joined.
    pub(super) fn line_of_others(&self, own: &Fleet) -> Vec<Span> {
        let mut held = Vec::new();
        for company in self.hosts() {
            let joints = self.joints_to(company);
            let rivals = self.rivals.iter().flat_map(|rivals| &rivals.all);
            for one in rivals.into_iter().filter(|one| one.id == company) {
                if let Some(fleet) = &one.seat.fleet {
                    held.extend(fleet.held(own, |line| cut_at(line, &joints)));
                }
            }
        }
        held
    }

    /// The towers and sheds on the lines its joints lead to. The original's trains take what
    /// they lack at whosever they pass (`0x004a7a30`, `0x004a7970`).
    pub(super) fn service_places_of_hosts(&self) -> Vec<(Supply, WorldPoint)> {
        let hosts = self.hosts();
        let theirs = self.others().iter();
        let buildings = theirs
            .filter(|one| hosts.contains(&one.company))
            .flat_map(|one| one.buildings.iter().map(move |building| (one, building)))
            .filter(|(_, one)| matches!(one.service, Service::Tower | Service::Shed));
        let supply = |service| match self.has_services() {
            true => Supply::of(service),
            false => Supply::ALL,
        };
        buildings
            .filter_map(|(of, one)| Some((supply(one.service), stands_on(of, one)?.1)))
            .collect()
    }

    /// Pays another company its share of what a train brought that ran over its line
    /// (`0x004abf00`): under *misc. revenue*, and one that was wound up as well.
    pub(super) fn pay_owner(&mut self, company: u32, sum: f64) {
        let all = self.rivals.iter().flat_map(|rivals| &rivals.all);
        let index = all.into_iter().position(|one| one.id == company);
        if let Some(index) = index.filter(|_| sum != 0.0) {
            self.as_any_rival(index, |session| session.credit_misc(sum));
        }
    }

    /// Lets the trains look for their ways anew after another company changed its track.
    pub(super) fn follow_others(&mut self) {
        let changes = self.changes_by_others();
        if self.others_seen == changes {
            return;
        }
        self.others_seen = changes;
        if self.hosts().is_empty() {
            return;
        }
        // A station of theirs that is gone is no stop any more, as one's own would not be.
        let trains = self.fleet.iter().flat_map(Fleet::stops);
        let gone = trains.filter(|id| *id >= BUILT_STATION_BASE && self.any_station(*id).is_none());
        let gone = gone.collect();
        self.trains_go_on_without(&gone);
    }
}

/// A line with the points of it among `places` added, where it has none.
fn cut_at(line: &[WorldPoint], places: &[WorldPoint]) -> Vec<WorldPoint> {
    use crate::track::{distance, nearest_on_segment, shared::JOINT_REACH};
    let mut cut = vec![line[0]];
    for pair in line.windows(2) {
        let on = |at: &&WorldPoint| {
            let away = distance(nearest_on_segment(**at, pair[0], pair[1]), **at);
            away <= JOINT_REACH && **at != pair[0] && **at != pair[1]
        };
        let mut here: Vec<WorldPoint> = places.iter().filter(on).copied().collect();
        here.sort_by(|a, b| distance(*a, pair[0]).total_cmp(&distance(*b, pair[0])));
        here.dedup();
        cut.extend(here);
        cut.push(pair[1]);
    }
    cut
}
