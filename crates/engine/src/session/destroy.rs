//! What an event destroys (`0x0042fc90`, `docs/evidence/event-property-v1.md`): track,
//! stations, trains and buildings, of one company or of all, in a territory or everywhere.
//!
//! No cash is paid. What a thing was paid for leaves its owner's books: track and trains
//! with the miscellaneous costs, a station with its upkeep, industry with its profits
//! (`0x0040e1e7`). Where the event names no company, everybody's goes, and with *all* and
//! *buildings* every house and industry of the map too.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use rt3_kit::companies::Line;
use rt3_kit::events::kind::Belongings;

use super::takedown::line_under;
use super::{Session, TakeDown};
use crate::effects::{DESTROYS, SEIZES};
use crate::freight::CELL_UNITS;
use crate::rules::Subject;
use crate::standing::{Building, Service};
use crate::track::{Stretch, WorldPoint};

impl Session {
    /// Whether events destroy as the original's do. A game kept by the first version of the
    /// events' rules has it for what is a rival's alone, and one with a single train not at
    /// all.
    pub(super) fn destroys_by_the_original(&self) -> bool {
        self.events_version() >= Some(DESTROYS) && self.fleet.is_some()
    }

    /// Destroys what an event names that is not a rival's alone: the player's, or
    /// everybody's where it names no company.
    pub(super) fn destroy(&mut self, what: Belongings, subject: Subject) {
        let territory = subject.territory;
        let own = self.own_party();
        if subject.company.is_some_and(|party| party != own) {
            return;
        }
        self.destroy_own(what, territory);
        if subject.company.is_none() {
            let count = self.rivals.as_ref().map_or(0, |rivals| rivals.all.len());
            for index in 0..count {
                self.destroy_of(index, what, territory);
            }
            if matches!(what, Belongings::All | Belongings::Buildings) {
                self.clear_buildings(territory);
            }
        }
        self.buildings_changed();
    }

    /// Whether a place is in a territory, or anywhere where none is named.
    pub(super) fn lies_in(&self, territory: Option<i32>) -> impl Fn(WorldPoint) -> bool {
        let map = self.land.as_ref().map(|land| Arc::clone(&land.map));
        move |at| {
            let here = || map.as_ref().and_then(|map| map.counted_at(at));
            territory.is_none_or(|territory| here() == Some(territory))
        }
    }

    /// The company's trains in a territory, or all of them where none is named: those with
    /// either end there (`+0x41` and `+0x45`), and by the third version those too that wait
    /// for stops. By the first the head of a train alone counts.
    pub(super) fn trains_in(&self, territory: Option<i32>) -> Vec<usize> {
        let version = self.events_version();
        let inside = self.lies_in(territory);
        let trains = self.trains().into_iter();
        let there = trains.filter(|train| {
            let Some(trip) = train.drawn else {
                let stands = || self.fleet.as_ref().and_then(|fleet| fleet.stands(train.id));
                return version >= Some(SEIZES)
                    && (territory.is_none() || stands().is_some_and(&inside));
            };
            let [x, z, _] = trip.movement.position().1;
            let last = || line_under(trip).first().is_some_and(|at| inside(*at));
            inside([x, z]) || (version >= Some(DESTROYS) && last())
        });
        there.map(|train| train.id).collect()
    }

    /// Takes a rival's trains, stations, industry or track off the map, all of it or what is
    /// in a territory. Of one that was wound up too, whose track still stands.
    pub(super) fn destroy_of(&mut self, index: usize, what: Belongings, territory: Option<i32>) {
        let whole = self.destroys_by_the_original();
        let work = |session: &mut Session| {
            let before: Vec<usize> = session.stations.iter().map(|one| one.id).collect();
            session.destroy_own(what, territory);
            session.know_ways();
            let lines = session.network.lines(&session.track_world());
            let own = session.own_standing();
            let buildings = own.map_or(&[][..], |own| &own.buildings);
            let services = session.services();
            let stands = |(index, one): &(usize, &Building)| match one.service {
                Service::Station(_) => session.stations.iter().any(|s| s.at == one.at),
                _ => services.contains(index),
            };
            let all = buildings.iter().enumerate();
            let gone = all.filter(|one| one.1.on.is_some() && !stands(one));
            let mut gone: Vec<usize> = gone.map(|(_, one)| one.slot).collect();
            // Those it built itself are known by their own ids.
            gone.extend(
                before
                    .iter()
                    .filter(|id| !session.stations.iter().any(|s| s.id == **id)),
            );
            (lines, gone)
        };
        let standing = match whole {
            true => self.as_any_rival(index, work),
            false => self.as_rival(index, work),
        };
        let inside = self.lies_in(territory);
        let (Some((lines, gone)), Some(rivals)) = (standing, &mut self.rivals) else {
            return;
        };
        rivals.changes += 1;
        let id = rivals.all[index].id;
        if self.shared_track {
            if let Some(network) = self.network.let_go(id, &lines) {
                self.network = network;
            }
        }
        if let Some(one) = rivals.railways.iter_mut().find(|one| one.company == id) {
            one.lines = lines;
            one.buildings.retain(|one| !gone.contains(&one.slot));
            if whole && matches!(what, Belongings::All | Belongings::Buildings) {
                one.works.retain(|(at, _)| !inside(*at));
            }
        }
        let prints = &mut self.live_site.footprints;
        prints.retain(|print| !gone.contains(&print.slot));
        self.follow_others();
        self.count_track();
    }

    /// The same of the company whose place it is.
    fn destroy_own(&mut self, what: Belongings, territory: Option<i32>) {
        let whole = self.destroys_by_the_original();
        let inside = self.lies_in(territory);
        let of = |kinds: &[Belongings]| what == Belongings::All || kinds.contains(&what);
        let nothing = BTreeSet::new;
        if of(&[Belongings::Trains]) {
            for id in self.trains_in(territory) {
                self.lose_train(id);
            }
        }
        let there = |session: &Session| {
            let all = session.pieces();
            let middle = |piece: &usize| {
                let (path, at) = all.place(*piece);
                let (from, to) = (at, at);
                let line = all.line(Stretch { path, from, to });
                let ends = line.first().zip(line.last());
                ends.is_some_and(|(a, b)| inside([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]))
            };
            let pieces = (0..all.count()).filter(middle).collect();
            let pieces = session.with_whole_bridges(&all, &pieces);
            (all, pieces)
        };
        if of(&[Belongings::Track]) {
            let (all, pieces) = there(self);
            // What stands at it goes too, and the trains on it.
            let held = self.pieces_held(&all);
            let mut stands: Vec<TakeDown> = Vec::new();
            for piece in &pieces {
                if let Some(one) = held.get(piece).filter(|one| !stands.contains(one)) {
                    stands.push(one.clone());
                }
            }
            while let Some(train) = self.train_at(&all, &pieces) {
                self.lose_train(train);
            }
            for one in stands {
                self.lose(&one, nothing(), 0.0);
            }
            // The numbers of the pieces are others now.
            let (_, pieces) = there(self);
            if !pieces.is_empty() {
                self.lose(&TakeDown::Track(Vec::new()), pieces, 0.0);
            }
        }
        // The first version took stations for buildings.
        if of(&[Belongings::Stations]) || (!whole && what == Belongings::Buildings) {
            let stations = self.stations.iter().filter(|one| inside(one.at));
            let stations: Vec<usize> = stations.map(|one| one.id).collect();
            for station in stations {
                self.lose(&TakeDown::Station(station), nothing(), 0.0);
            }
            let at = |building: usize| Some(self.own_standing()?.buildings[building].at);
            let services: Vec<usize> = self
                .services()
                .into_iter()
                .filter(|one| at(*one).is_some_and(&inside))
                .collect();
            for building in services {
                self.lose(&TakeDown::Service(building), nothing(), 0.0);
            }
        }
        if whole && of(&[Belongings::Buildings]) {
            self.lose_industries(&inside);
        }
    }

    /// A train is gone, and what was paid for it with it.
    fn lose_train(&mut self, id: usize) {
        let paid = self.fleet.as_ref().and_then(|fleet| fleet.paid_for(id));
        self.retire_train(id);
        if self.destroys_by_the_original() && self.prices.is_some() {
            let paid = paid.unwrap_or(0.0);
            self.player.costs += paid;
            self.note_line(Line::MiscCosts, -paid);
        }
    }

    /// The company's industries at some places are gone.
    fn lose_industries(&mut self, inside: &impl Fn(WorldPoint) -> bool) {
        let Some(carriage) = &self.carriage else {
            return;
        };
        let mut freight = carriage.freight(self.tick);
        let lies = |works: usize| {
            let placed = &freight.map().buildings[works];
            inside([placed.x * CELL_UNITS, placed.z * CELL_UNITS])
        };
        let owned = self.own_industries().into_keys();
        let gone: Vec<usize> = owned.filter(|works| lies(*works)).collect();
        freight.lose_buildings(&gone);
        drop(freight);
        let written_off = self.strike_industries(&gone);
        self.player.revenue -= written_off;
        self.note_line(Line::IndustryProfits, -written_off);
    }

    /// Every building of the map in a territory is gone, whoever's it was not.
    fn clear_buildings(&mut self, territory: Option<i32>) {
        let inside = self.lies_in(territory);
        let Some(carriage) = &self.carriage else {
            return;
        };
        let mut freight = carriage.freight(self.tick);
        let standing = freight.standing();
        let there = standing.filter(|(_, one)| inside([one.x * CELL_UNITS, one.z * CELL_UNITS]));
        let gone: Vec<usize> = there.map(|(index, _)| index).collect();
        freight.lose_buildings(&gone);
    }

    /// What the company's industries stand at in its books, by their numbers.
    fn own_industries(&self) -> BTreeMap<usize, f64> {
        let industry = self.industry.as_deref();
        industry.map_or_else(BTreeMap::new, |industry| industry.owned().clone())
    }
}
