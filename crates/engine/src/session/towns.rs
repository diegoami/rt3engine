//! The towns' monthly step in a game (#494): when it comes, and what the game knows of a
//! place or a building that the freight's model does not ([`crate::freight::Wider`]).

use std::collections::BTreeSet;
use std::sync::Arc;

use super::*;
use crate::freight::{Bodies, Covered, Wider, CELL_UNITS, TOWNS_NAMED_VERSION};
use crate::industry::check_site;
use crate::industry::BUILT_WORKS_BASE;
use crate::site::rectangle_by;
use crate::territory::piece_middles;
use crate::track::{
    crossed_owner, distance, inside_polygon, polygons_overlap, segment_crosses_polygon,
};

/// How far around a new building no track may lie (`0x00494240`), beside its own ground.
const CLEAR_OF_TRACK: f64 = CELL_UNITS;

/// How near the track of another company makes a building dear to take down, how near it
/// still counts, and how far away track is looked for, in terrain cells (`0x005c873c`,
/// `0x005c9ac8`, `0x005c8d4c`).
const NEAR_OTHERS: f64 = 15.0;
const STILL_NEAR: f64 = 25.0;
const SEEN: f64 = 40.0;
/// What the original takes for the distance where none is seen.
const NONE_NEAR: f64 = 999.0;

/// A building in the way of something.
#[derive(Debug, Clone, PartialEq)]
pub struct Building {
    /// Its number, as an order names it.
    pub building: usize,
    pub kind: String,
    /// What it costs to take away; `None` where it cannot go.
    pub cost: Option<f64>,
}

/// A building the game drew that is no industry, as it is shown.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawnBuilding {
    pub building: usize,
    /// The type it is shown as, by the installation's name.
    pub model: String,
    /// Its turn in radians, and half its width and depth before it.
    pub heading: f64,
    pub half: [f64; 2],
    /// The corners of its ground.
    pub corners: Vec<WorldPoint>,
}

fn middle_of(corners: &[WorldPoint]) -> WorldPoint {
    let count = corners.len().max(1) as f64;
    [0, 1].map(|axis| corners.iter().map(|at| at[axis]).sum::<f64>() / count)
}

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

    /// The building on whose ground a place lies, whoever owns it, in a game that has
    /// buildings in the way.
    pub fn building_at(&self, at: WorldPoint) -> Option<Building> {
        let obstacles = self.obstacles.as_ref()?;
        let building = match obstacles.covered.at(at) {
            Some((building, _)) => building,
            None => self.building_of_the_map(at)?,
        };
        let freight = self.carriage.as_ref()?.freight(self.tick);
        let kind = freight.map().buildings.get(building)?.kind;
        if obstacles.bodies.is_of_a_railway(kind) {
            return None;
        }
        let kind = freight.map().kinds[kind].name.clone();
        drop(freight);
        let cost = self.may_take_down(&TakeDown::Building(building));
        let cost = match cost {
            Ok((_, cost)) => Some(cost),
            Err(TakeDownRefusal::TooExpensive(short)) => Some(short.cost as f64),
            Err(_) => None,
        };
        Some(Building {
            building,
            kind,
            cost,
        })
    }

    /// The types that [`Session::drawn_buildings`] can name in this game.
    pub fn building_looks(&self) -> Vec<String> {
        let bodies = self.obstacles.as_ref().map(|one| &one.bodies);
        let all = bodies.into_iter().flat_map(|bodies| bodies.all_looks());
        all.map(str::to_string).collect()
    }

    /// How a building stands that the game drew, in a game that has them in the way: the type
    /// it is shown as, its turn in radians, and half its width and depth before it.
    pub fn building_look(&self, building: usize) -> Option<(String, f64, [f64; 2])> {
        let bodies = &self.obstacles.as_ref()?.bodies;
        let freight = self.carriage.as_ref()?.freight(self.tick);
        let placed = freight.map().buildings.get(building)?;
        let look = bodies
            .is_drawn(building)
            .then(|| bodies.look(building, placed));
        look?.map(|(model, heading, half)| (model.to_string(), heading, half))
    }

    /// How many stars the original gives the town with its marker there, five at the most;
    /// `None` where no town stands or the map has no freight. For the eye alone.
    pub fn town_stars(&self, at: WorldPoint) -> Option<f64> {
        const A_STAR: f64 = 25.0;
        let standing = (self.freight()?).town_standing(at.map(|part| part / CELL_UNITS))?;
        Some((f64::from(standing) / A_STAR).min(5.0))
    }

    /// The buildings the game drew that are no industry, as they stand now, in a game that has
    /// them in the way: houses, churches, schools and shops.
    pub fn drawn_buildings(&self) -> Vec<DrawnBuilding> {
        let (Some(obstacles), Some(carriage)) = (&self.obstacles, &self.carriage) else {
            return Vec::new();
        };
        let freight = carriage.freight(self.tick);
        let map = freight.map();
        let bodies = &obstacles.bodies;
        let drawn = freight.standing().filter(|(building, placed)| {
            bodies.is_drawn(*building) && !map.kinds[placed.kind].industry
        });
        drawn
            .filter_map(|(building, placed)| {
                let (model, heading, half) = bodies.look(building, placed)?;
                Some(DrawnBuilding {
                    building,
                    model: model.to_string(),
                    heading,
                    half,
                    corners: bodies.outline(building, placed)?,
                })
            })
            .collect()
    }

    /// The fields of the farms that the game drew and that stand now, by the farm's number:
    /// what is sown, by the installation's name for it (`wheat1`), and where. None in a game
    /// that has no drawn buildings in the way, and none for a farm of a save or a later one.
    pub fn fields(&self) -> Vec<(usize, String, crate::freight::Field)> {
        let (Some(obstacles), Some(carriage)) = (&self.obstacles, &self.carriage) else {
            return Vec::new();
        };
        let freight = carriage.freight(self.tick);
        let fields = freight.standing().filter_map(|(building, placed)| {
            let (crop, field) = obstacles.bodies.field(building, placed)?;
            Some((building, crop.to_string(), field))
        });
        fields.collect()
    }

    /// What a building is, and the corners of the ground it covers.
    pub fn building_ground(&self, building: usize) -> Option<(String, Vec<WorldPoint>)> {
        let obstacles = self.obstacles.as_ref()?;
        let freight = self.carriage.as_ref()?.freight(self.tick);
        let placed = freight.map().buildings.get(building)?;
        let at = [placed.x, placed.z].map(|at| at * CELL_UNITS);
        let mut prints = self.live_site.footprints.iter();
        let print = prints.find(|print| distance(middle_of(&print.polygon), at) < 1.0);
        let corners = match print {
            Some(print) => print.polygon.clone(),
            None => obstacles.bodies.outline(building, placed)?,
        };
        Some((freight.map().kinds[placed.kind].name.clone(), corners))
    }

    /// The building that stood on the map from the start on whose footprint a place lies.
    fn building_of_the_map(&self, at: WorldPoint) -> Option<usize> {
        let mut prints = self.live_site.footprints.iter();
        let print = prints.find(|print| inside_polygon(at, &print.polygon))?;
        let middle = middle_of(&print.polygon);
        let freight = self.carriage.as_ref()?.freight(self.tick);
        let there = |x: f64, z: f64| distance([x * CELL_UNITS, z * CELL_UNITS], middle) < 1.0;
        let mut all = freight.standing();
        let found = all.find(|(_, placed)| there(placed.x, placed.z));
        found.map(|(building, _)| building)
    }

    /// What the original's bulldozer asks for a building that nobody owns (`0x0044b160`): what
    /// it would be sold for, a house times its size, times the map's effect, and more near the
    /// track of another company.
    pub(super) fn building_price(&self, building: usize) -> Result<f64, TakeDownRefusal> {
        let unknown = TakeDownRefusal::UnknownBuilding { building };
        let (Some(obstacles), Some(carriage)) = (&self.obstacles, &self.carriage) else {
            return Err(unknown);
        };
        // The books are let go of before anything else asks for them.
        let (worth, at, size, name) = {
            let freight = carriage.freight(self.tick);
            let map = freight.map();
            let Some((worth, placed)) = freight.worth(building).zip(map.buildings.get(building))
            else {
                return Err(unknown);
            };
            // What is a railway's own goes by orders of its own.
            if obstacles.bodies.is_of_a_railway(placed.kind) {
                return Err(unknown);
            }
            let at = [placed.x, placed.z].map(|at| at * CELL_UNITS);
            let name = map.kinds[placed.kind].name.clone();
            (worth as f64, at, placed.size, name)
        };
        let own = self
            .industry(building)
            .is_some_and(|one| one.owned.is_some());
        let mut works = self.others().iter().flat_map(|one| &one.works);
        if own || works.any(|(place, _)| distance(at, *place) < 1.0) {
            return Err(TakeDownRefusal::BuildingOwned { building, name });
        }
        // Houses alone are no works and no public building.
        let times = match name.starts_with("House") {
            true => f64::from(size.max(1)),
            false => 1.0,
        };
        Ok((worth * times * self.dearness("bulldoze-cost") * self.dear_near_others(at)).trunc())
    }

    /// Twice the price where another company's track is within [`NEAR_OTHERS`] cells, and
    /// twice that again where it is much nearer than the player's own.
    fn dear_near_others(&self, at: WorldPoint) -> f64 {
        let apart = |to: WorldPoint| ((to[0] - at[0]).abs() + (to[1] - at[1]).abs()) / CELL_UNITS;
        let least = |all: &mut dyn Iterator<Item = WorldPoint>| {
            let near = all.map(apart).filter(|apart| *apart < SEEN);
            near.fold(NONE_NEAR, f64::min)
        };
        let legs = self.others().iter().flat_map(|one| &one.lines);
        let theirs = least(&mut legs.flat_map(|line| line.surface().map(|leg| leg[0])));
        let own = self.network.paths().iter();
        let own = least(&mut own.flat_map(|path| piece_middles(path)));
        let mut factor = 1.0;
        if theirs < NEAR_OTHERS {
            factor = 2.0;
        }
        if theirs < STILL_NEAR && theirs + NEAR_OTHERS < own {
            factor *= 2.0;
        }
        factor
    }

    /// A building goes, and with it what it kept from being built there.
    pub(super) fn clear_building(&mut self, building: usize) {
        let Some(carriage) = &self.carriage else {
            return;
        };
        let mut freight = carriage.freight(self.tick);
        let Some(placed) = freight.map().buildings.get(building) else {
            return;
        };
        let at = [placed.x, placed.z].map(|at| at * CELL_UNITS);
        freight.lose_buildings(&[building]);
        drop(freight);
        let prints = &mut self.live_site.footprints;
        prints.retain(|print| {
            print.slot >= BUILT_WORKS_BASE || distance(middle_of(&print.polygon), at) >= 1.0
        });
        self.buildings_changed();
    }

    /// The nearest place to one, at most so far from it, where a trackside station of a
    /// heading may stand, looked for in rings a quarter of a terrain cell apart.
    pub fn station_near(&self, at: WorldPoint, heading: f64, most: f64) -> Option<WorldPoint> {
        const RING: f64 = CELL_UNITS / 4.0;
        let allowed = |at: &WorldPoint| self.check_trackside_station(*at, heading).is_ok();
        if allowed(&at) {
            return Some(at);
        }
        let angles = self.angles;
        let rings = 1..=(most / RING) as usize;
        rings
            .flat_map(|ring| {
                let around = ring * 8;
                (0..around).map(move |nth| {
                    let turn = nth as f64 / around as f64 * std::f64::consts::TAU;
                    let far = ring as f64 * RING;
                    let (sin, cos) = angles.sin_cos(turn);
                    [at[0] + cos * far, at[1] + sin * far]
                })
            })
            .find(allowed)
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
        if !(1..=TOWNS_NAMED_VERSION).contains(&version)
            || !self.orders.is_empty()
            || self.tick != 0
        {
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
        if self.sandbox().is_some_and(|chosen| chosen.no_growth) {
            return;
        }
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
            let around = rectangle_by(
                world.angles,
                at,
                0.0,
                half.map(|half| half + CLEAR_OF_TRACK),
            );
            let across = |a: WorldPoint, b: WorldPoint| segment_crosses_polygon(a, b, &around);
            if self.network.crossed_on_the_surface(across).is_some()
                || crossed_owner(&world, &around, across).is_some()
            {
                return false;
            }
            if at_shore {
                // It stands in the water, which is no ground for another.
                let ground = rectangle_by(world.angles, at, 0.0, half);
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
