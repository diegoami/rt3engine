//! The railway a game starts with (#420, `docs/evidence/standing-railways-v1.md`): the
//! company's own is put on the network, with its stations, trains, industry and what they
//! stand at in its books; the others' are kept to be drawn and to be in the way.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::fleet::Fleet;
use super::{BuiltStation, Session, BUILT_STATION_BASE};
use crate::freight::CELL_UNITS;
use crate::services::Supply;
use crate::standing::{Count, LeftOut, Line, Piece, Railway, Railways, Service};
use crate::track::{distance, far_apart, WorldPoint, STATION_CATCHMENT};

/// Declared: how much further than a small station a medium and a large one reach for the
/// towns they serve, as the cells they sell from do (`0x0047f320`: 1.25, 2 and 3).
const REACHES: [f64; 3] = [1.0, 1.6, 2.4];

/// A railway that is another company's, at a place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OthersTrack<'a> {
    pub owner: &'a Railway,
    /// How far from the place its line is, in world units.
    pub away: f64,
}

/// The nearest line of another company's to a place, if one is within `reach`.
pub fn others_track(others: &[Railway], at: WorldPoint, reach: f64) -> Option<OthersTrack<'_>> {
    let away = |line: &Line| {
        if line.is_far_from(&[at], reach) {
            return f64::INFINITY;
        }
        let legs = line.points().windows(2);
        let near = legs.filter(|leg| !far_apart(leg, &[at], reach));
        near.map(|leg| distance(crate::track::nearest_on_segment(at, leg[0], leg[1]), at))
            .fold(f64::INFINITY, f64::min)
    };
    others
        .iter()
        .flat_map(|owner| owner.lines.iter().map(move |line| (owner, line)))
        .map(|(owner, line)| OthersTrack {
            owner,
            away: away(line),
        })
        .filter(|one| one.away <= reach)
        .min_by(|a, b| a.away.total_cmp(&b.away))
}

impl Session {
    /// Gives the game what stands on its map, a boot input: in a game with several trains
    /// and the map's freight, after its places and its site and before any order, or
    /// `None`. The company's own railway is its own from the first day.
    pub fn with_railways(mut self, mut standing: Railways) -> Option<Session> {
        if self.shares_track() && !standing.joints.is_empty() {
            let left = crate::standing::LeftOut::JointWithAnother;
            standing.left_out.remove(&left);
        }
        if self.fleet.is_none() || self.carriage.is_none() {
            return None;
        }
        if !self.orders.is_empty() || self.tick != 0 || self.standing.is_some() {
            return None;
        }
        if let Some(fleet) = &mut self.fleet {
            fleet.has_record(standing.record);
        }
        if standing.is_empty() {
            return Some(self);
        }
        self.standing = Some(Arc::new(standing));
        self.boot_digest.take();
        self.outcome = super::Outcome::Pending;
        self.start_rules();
        Some(self)
    }

    /// What stood on the map as the game began.
    pub fn railways(&self) -> Option<&Railways> {
        self.standing.as_deref()
    }

    /// The railway the company started with, and the buildings of those it bought since,
    /// after its own.
    pub fn own_standing(&self) -> Option<&Railway> {
        self.grown.as_deref().or_else(|| self.started_with())
    }

    /// The railway the company started with alone.
    fn started_with(&self) -> Option<&Railway> {
        self.standing.as_deref()?.own.as_ref()
    }

    /// What of the railway the company started with is left out or taken otherwise, and how
    /// much of it.
    pub fn not_taken_over(&self) -> BTreeMap<LeftOut, usize> {
        let mut left = self
            .railways()
            .map_or_else(BTreeMap::new, |standing| standing.left_out.clone());
        let trains = self.started_with().map_or(&[][..], |own| &own.trains);
        let idle = trains.iter().filter(|train| train.stops.is_empty()).count();
        let found = [
            (LeftOut::TrainWithoutStops, idle),
            (LeftOut::TrainWithoutWay, self.without_way),
            (LeftOut::UnknownIndustry, self.without_works),
        ];
        left.extend(found.into_iter().filter(|(_, count)| *count > 0));
        left
    }

    /// Whether a station stood as the game began. No undo takes one away, and no other gets
    /// its id.
    pub fn stood(&self, station: usize) -> bool {
        let count = self.started_with().map_or(0, |own| own.stations().count());
        let first = self.first_station();
        (first..first + count).contains(&station)
    }

    /// The id of the company's first station.
    pub(super) fn first_station(&self) -> usize {
        let numbers = self
            .guest
            .as_ref()
            .map_or(self.numbers, |guest| guest.numbers);
        BUILT_STATION_BASE + numbers * super::rivals::STATION_IDS
    }

    /// The pieces of the railway the company started with, by kind, with the second tracks
    /// laid beside them since: all, or those whose
    /// middle lies in a territory.
    pub fn standing_count(&self, territory: Option<i32>) -> Count {
        let mut count = Count::default();
        // As far as it still stands.
        let Some(lines) = self.network.standing_lines() else {
            return count;
        };
        let map = self.territories();
        let pieces = lines.iter().enumerate().flat_map(|(path, line)| {
            let laid = self.network.layouts(path).into_iter();
            let laid = laid.zip(self.network.wires(path));
            line.whole_pieces().zip(laid)
        });
        for ((piece, middle), (layout, electric)) in pieces {
            let within = territory.is_none_or(|territory| {
                map.and_then(|map| map.counted_at(middle)) == Some(territory)
            });
            if within {
                count.take(&Piece {
                    layout,
                    electric,
                    ..*piece
                });
            }
        }
        count
    }

    /// Whether the company has electric track.
    pub fn has_wire(&self) -> bool {
        self.network.has_wire()
    }

    /// The nearest line of another company's to a place, if one is within `reach`.
    pub fn others_track(&self, at: WorldPoint, reach: f64) -> Option<OthersTrack<'_>> {
        others_track(self.others(), at, reach)
    }

    /// The railways of other companies as they stand now, whether those are wound up or
    /// not.
    pub fn others(&self) -> &[Railway] {
        if let Some(guest) = &self.guest {
            return guest.others();
        }
        match &self.rivals {
            Some(rivals) => rivals.railways(),
            None => self.railways().map_or(&[], |all| &all.others),
        }
    }

    /// Tells the freight where all towers and sheds stand, whoever has them, in a game where
    /// they count for those who travel.
    pub(super) fn tell_of_posts(&mut self) {
        let carriage = self.carriage.as_ref();
        if !carriage.is_some_and(|carriage| carriage.counts_posts()) {
            return;
        }
        let railways = self.own_standing().into_iter().chain(self.others());
        let buildings = railways.flat_map(|one| &one.buildings);
        let posts = buildings.filter(|one| matches!(one.service, Service::Tower | Service::Shed));
        let posts: Vec<WorldPoint> = posts.map(|one| one.at).collect();
        if let Some(carriage) = &mut self.carriage {
            carriage.know_posts(self.tick, &posts);
        }
    }

    /// Where the service towers and maintenance sheds stand on the company's track, and
    /// what a train that is low takes on there. Where stations serve, each serves as one.
    pub(super) fn service_places(&self) -> Vec<(Supply, WorldPoint)> {
        let buildings = self.own_standing().map_or(&[][..], |own| &own.buildings);
        let supply = |service| match self.stations_serve() {
            true => Supply::ALL,
            false => Supply::of(service),
        };
        let places = self.services().into_iter().map(|index| &buildings[index]);
        places
            .filter_map(|one| Some((supply(one.service), one.on?.1)))
            .collect()
    }

    /// Puts the company's railway where it stood before the first order. The events of the
    /// scenario's start find it there.
    pub(super) fn stand_railway(&mut self) {
        let Some(standing) = self.standing.clone() else {
            return;
        };
        self.live_site = self.site.clone();
        self.stations.clear();
        self.kept = None;
        self.aside = super::Aside::default();
        self.player_train_id = 0;
        self.fleet = self.fleet.take().map(|fleet| Fleet::of(fleet.version()));
        if let Some(own) = &standing.own {
            self.stand_own(own);
        }
        self.count_track();
    }

    pub(super) fn stand_own(&mut self, own: &Railway) {
        // The ids of the stations, by their place among the buildings; the towers and
        // sheds have none.
        let first = self.first_station();
        let mut ids = Vec::with_capacity(own.buildings.len());
        let mut stands = Vec::new();
        for one in &own.buildings {
            let Some((line, at)) = one.on else {
                ids.push(None);
                continue;
            };
            let id = first + stands.len();
            let is_station = matches!(one.service, Service::Station(_));
            if is_station {
                stands.push((id, line, at));
            }
            ids.push(is_station.then_some(id));
        }
        self.network = crate::track::Network::standing(own.lines.clone(), &stands);
        if self.shares_track() && self.guest.is_none() {
            let joints = self.standing.as_ref().map(|all| all.joints.clone());
            for (line, end, company) in joints.into_iter().flatten() {
                self.network.stand_joint(line, end, company);
            }
        }
        for (one, id) in own.buildings.iter().zip(&ids) {
            let (&Some(id), Service::Station(size)) = (id, one.service) else {
                continue;
            };
            let size = size.min(2);
            let serves = self.served_from(one.at, STATION_CATCHMENT * REACHES[size]);
            let footprints = self.live_site.footprints.iter_mut();
            for footprint in footprints.filter(|print| print.slot == one.slot) {
                footprint.slot = id;
            }
            self.stations.push(BuiltStation {
                id,
                at: one.at,
                heading: one.heading,
                label: one.name.clone(),
                serves,
                size,
                built: Some(one.built),
            });
            if let Some(carriage) = &mut self.carriage {
                carriage.open_station(self.tick, (id, size), one.at, one.built);
                if self.guest.is_some() {
                    carriage.stood_since(id, one.at, one.built);
                }
            }
        }
        let keeps = |fleet: &Fleet| fleet.version() >= super::KEEPS_ITS_GOODS;
        if self.fleet.as_ref().is_some_and(keeps) {
            if let Some(carriage) = &self.carriage {
                for held in &own.memories {
                    let id = |place: usize| ids.get(place).copied().flatten();
                    let sent = held.sent.and_then(|(to, _)| id(to));
                    if let Some(station) = id(held.station) {
                        carriage.remember(self.tick, station, held, sent);
                    }
                }
            }
        }
        let month = self.month();
        if let Some(fleet) = &mut self.fleet {
            for line in &own.lines {
                fleet.ran_before(line, month);
            }
            fleet.has_record(own.record);
        }
        let over = self
            .date()
            .map_or(0, |date| u32::from(date.month).saturating_sub(1));
        let known = self.saved_calendar.is_some() && self.guest.is_none();
        if let Some(carriage) = self.carriage.as_mut().filter(|_| known) {
            for (id, years) in ids.iter().zip(&own.building_moved) {
                if let Some(id) = id {
                    carriage.moved_before(*id, years, over);
                }
            }
        }
        self.without_works = self.own_works(&own.works);
        self.without_way = self.put_trains(&own.trains, &ids);
    }

    /// Gives the company the industry the map has for it; how many are not among the map's.
    fn own_works(&mut self, works: &[(WorldPoint, f64)]) -> usize {
        let mut lost = 0;
        for (at, paid) in works {
            let found = self.freight().and_then(|freight| {
                let map = freight.map();
                map.buildings.iter().position(|placed| {
                    let there = [placed.x * CELL_UNITS, placed.z * CELL_UNITS];
                    freight.keeps_accounts(placed.kind) && distance(there, *at) < 1.0
                })
            });
            match found.filter(|_| self.industry.is_some()) {
                Some(works) => self.take_over(works, *paid),
                None => lost += 1,
            }
        }
        lost
    }
}
