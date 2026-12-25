//! The towns' monthly step in a game (#494): when it comes, and what the game knows of a
//! place or a building that the freight's model does not ([`crate::freight::Wider`]).

use super::*;
use crate::freight::{Wider, CELL_UNITS, TOWNS_VERSION};
use crate::industry::check_site;
use crate::site::rectangle;
use crate::track::{crossed_owner, distance, polygons_overlap, segment_crosses_polygon};

/// How far around a new building no track may lie (`0x00494240`), beside its own ground.
const CLEAR_OF_TRACK: f64 = CELL_UNITS;

impl Session {
    /// Lets the map's towns gain and lose buildings by the rules of a version, a boot
    /// input: in a game with the map's freight, before any order, or `None`.
    pub fn with_towns_of(mut self, version: u32) -> Option<Session> {
        self.start?;
        if version != TOWNS_VERSION || !self.orders.is_empty() || self.tick != 0 {
            return None;
        }
        if !self.carriage.as_mut()?.let_towns_change() {
            return None;
        }
        self.boot_digest.take();
        Some(self)
    }

    /// Whether towns gain and lose buildings in this game.
    pub fn towns_change(&self) -> bool {
        let carriage = self.carriage.as_ref();
        carriage.is_some_and(|carriage| carriage.towns_change())
    }

    /// The year that begins is the date's now.
    pub(super) fn towns_year(&mut self) {
        let Some((date, start)) = self.date().zip(self.start) else {
            return;
        };
        if let Some(carriage) = &self.carriage {
            let years = date.year as i32 - start.year as i32;
            carriage.freight(self.tick).towns_year(years);
        }
    }

    /// A month has begun.
    pub(super) fn change_towns(&mut self) {
        let Some(carriage) = &self.carriage else {
            return;
        };
        let mut freight = carriage.freight(self.tick);
        let built = self.built_industries();
        let by_company = |building| built.iter().any(|one| one.works == building);
        // What other companies have, by its place on the map.
        let works = self.others().iter().flat_map(|one| &one.works);
        let theirs: Vec<usize> = works
            .filter_map(|(at, _)| {
                let mut all = freight.standing();
                let there = |x: f64, z: f64| distance([x * CELL_UNITS, z * CELL_UNITS], *at) < 1.0;
                let found = all.find(|(_, placed)| there(placed.x, placed.z));
                found.map(|(index, _)| index)
            })
            .collect();
        let owned = |building| theirs.contains(&building);
        let rules = self.industry_rules();
        let kinds = freight.map().kinds.iter();
        let grounds: Vec<([f64; 2], bool)> = kinds
            .map(|kind| {
                let half = rules.and_then(|rules| rules.get(&kind.name));
                (
                    half.map_or([CELL_UNITS / 2.0; 2], |one| one.half),
                    kind.port,
                )
            })
            .collect();
        let world = SessionTrackWorld {
            rights: None,
            ..self.track_world()
        };
        let clear = |kind: usize, at: [f64; 2]| {
            let (half, at_shore) = grounds[kind];
            let at = at.map(|at| at * CELL_UNITS);
            let around = rectangle(at, 0.0, half.map(|half| half + CLEAR_OF_TRACK));
            let across = |a: WorldPoint, b: WorldPoint| segment_crosses_polygon(a, b, &around);
            if self.network.crossed_on_the_surface(across).is_some()
                || crossed_owner(&world, &around, across).is_some()
            {
                return false;
            }
            if at_shore {
                // It stands in the water, which is no ground for another.
                let ground = rectangle(at, 0.0, half);
                let mut sites = self.live_site.footprints.iter();
                return !sites.any(|site| polygons_overlap(&ground, &site.polygon));
            }
            check_site(&world, &self.network, (at, 0.0), half, &[]).is_ok()
        };
        let changed = freight.change_towns(&Wider {
            by_company: &by_company,
            owned: &owned,
            clear: &clear,
        });
        drop(freight);
        if changed != Default::default() {
            self.buildings_changed();
        }
    }
}
