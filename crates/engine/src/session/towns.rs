//! The towns' monthly step in a game (#494): when it comes, and what the game knows of a
//! place or a building that the freight's model does not ([`crate::freight::Wider`]).

use std::collections::BTreeSet;
use std::sync::Arc;

use super::*;
use crate::freight::{Bodies, Covered, Wider, CELL_UNITS, TOWNS_VERSION};
use crate::industry::check_site;
use crate::site::rectangle;
use crate::track::{crossed_owner, distance, polygons_overlap, segment_crosses_polygon};

/// How far around a new building no track may lie (`0x00494240`), beside its own ground.
const CLEAR_OF_TRACK: f64 = CELL_UNITS;

/// The buildings that a game drew, as they are in the way of what is built.
#[derive(Debug, Clone)]
pub(super) struct Obstacles {
    bodies: Arc<Bodies>,
    pub covered: Arc<Covered>,
}

impl Session {
    /// Puts the buildings a game drew in the way of track, stations and works, as those of
    /// the map are, a boot input: in a game with goods, before any order, or `None`.
    pub fn with_obstacles(mut self, bodies: Bodies) -> Option<Session> {
        if !self.orders.is_empty() || self.carriage.is_none() {
            return None;
        }
        self.obstacles = Some(Obstacles {
            covered: Arc::new(Covered::none(&bodies)),
            bodies: Arc::new(bodies),
        });
        self.cover_ground();
        self.boot_digest.take();
        Some(self)
    }

    /// Whether the buildings a game drew are in the way.
    pub fn has_obstacles(&self) -> bool {
        self.obstacles.is_some()
    }

    /// Looks again at what the buildings cover. What the player built has its own ground.
    pub(super) fn cover_ground(&mut self) {
        let (Some(obstacles), Some(carriage)) = (&self.obstacles, &self.carriage) else {
            return;
        };
        let built = self.built_industries();
        let known = |building| built.iter().any(|one| one.works == building);
        let covered = obstacles
            .bodies
            .covered(&carriage.freight(self.tick), known);
        if let Some(obstacles) = &mut self.obstacles {
            obstacles.covered = Arc::new(covered);
        }
    }

    /// Lets the map's towns gain and lose buildings by the rules of a version, a boot
    /// input: in a game with the map's freight, before any order, or `None`.
    pub fn with_towns_of(mut self, version: u32) -> Option<Session> {
        self.start?;
        if !(1..=TOWNS_VERSION).contains(&version) || !self.orders.is_empty() || self.tick != 0 {
            return None;
        }
        if !self.carriage.as_mut()?.let_towns_change(version) {
            return None;
        }
        self.boot_digest.take();
        Some(self)
    }

    /// Whether towns gain and lose buildings in this game.
    pub fn towns_change(&self) -> bool {
        let carriage = self.carriage.as_ref();
        carriage.is_some_and(|carriage| carriage.towns_version().is_some())
    }

    /// The year that begins is the date's now.
    pub(super) fn towns_year(&mut self) {
        let Some((date, start)) = self.date().zip(self.start) else {
            return;
        };
        if let Some(carriage) = &self.carriage {
            let years = date.year as i32 - start.year as i32;
            let paid = self.prices.is_some();
            carriage.freight(self.tick).towns_year(years, paid);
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
            covered: None,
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
        let mut reached: BTreeSet<usize> = BTreeSet::new();
        for station in self.built_stations() {
            reached.extend(freight.stop_cells(station.id));
        }
        let map = freight.map();
        let closed = changed.gone.iter().copied().filter(|building| {
            let placed = &map.buildings[*building];
            let cell = map.ground.cell_at(placed.x, placed.z);
            map.kinds[placed.kind].industry && cell.is_some_and(|cell| reached.contains(&cell))
        });
        let closed: Vec<usize> = closed.collect();
        drop(freight);
        if changed != Default::default() {
            self.buildings_changed();
        }
        for building in closed {
            self.tell(Voice::Closed(building));
        }
    }

    /// The type and the place of an industry that a town took down, by its number.
    pub fn closed_industry(
        &self,
        works: usize,
    ) -> Option<(&crate::industry::IndustryType, WorldPoint)> {
        let freight = self.freight().filter(|freight| freight.is_gone(works))?;
        let map = freight.map();
        let placed = &map.buildings[works];
        let one = self.industry_rules()?.get(&map.kinds[placed.kind].name)?;
        Some((one, [placed.x * CELL_UNITS, placed.z * CELL_UNITS]))
    }

    /// How many buildings there ever were, and how many of them went: it is another number
    /// whenever the industries of the map are others.
    pub fn buildings_moved(&self) -> usize {
        self.freight().map_or(0, |freight| {
            let all = freight.map().buildings.len();
            2 * all - freight.standing().count()
        })
    }
}
