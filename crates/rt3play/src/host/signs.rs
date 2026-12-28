//! What is written over the world so that the player's own things are found in it
//! (#416): a plate with its name at each station and train, and a coin on each
//! industry the company can buy or has bought. They are drawn over the finished
//! frame: nothing of them is in the scene, is picked or is saved, and what they name
//! keeps its size.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use client_core::scene::{self, FootprintInput, ModelInput};
use client_core::session_scene::{rivals_train, rivals_train_id, train_placement, DrawnTrain};
use client_core::view::ZoomLevel;
use client_core::{Tool, WorldPoint};
use engine::pull::Haul;
use engine::session::{Outcome, TrainStatus};
use raster2d::Frame;

use super::{distance, world, SessionHost};
use crate::chrome::Holdings;
use crate::landmarks::{self, Names, Plate};
use crate::on_card::{BuiltKey, TrainSmoke};
use crate::sounds::around::{Site, Weather};
use crate::sounds::nature::{Land, Place};
use crate::sounds::speech::{Moment, Story};
use crate::sounds::trains::{Listener, Running, Trouble};

/// Beyond the numbers of trains: of what a wrecked one lets out.
const MISHAP: usize = 1 << 40;
/// The place of a service tower, and its water.
type Pouring = (WorldPoint, Vec<gpu3d::Smoke>);
/// All of them, and as of when.
pub(super) type Towers = (Option<BuiltKey>, Vec<Pouring>);
/// A train is served at the tower that is so near to its head, in world units.
const AT_A_TOWER: f64 = 200.0;
const TOWER: &str = "ServiceTower";

fn trouble_of(status: &TrainStatus) -> Option<Trouble> {
    let trouble = status.haul?.trouble?;
    Some(match trouble.crash {
        true => Trouble::Crashed,
        false => Trouble::BrokenDown,
    })
}

/// How far a plate is from what it names, in pixels, besides what that covers: about
/// so many world units of a station and of a train.
const AWAY: f64 = 14.0;
const MOST_AWAY: f64 = 60.0;
const STATION_REACH: f64 = 40.0;
const TRAIN_REACH: f64 = 14.0;
/// How far behind its head a train is looked at for the way it runs.
const TRAIN_BEHIND: f64 = 60.0;
/// How high a coin hangs over the middle of an industry, in world units and pixels.
const COIN_UP: (f64, f64) = (30.0, 6.0);
/// The radar's marks move by steps of this many world units, so that one that does
/// not change does not make the window draw again.
const MARK_STEP: f64 = 100.0;

impl SessionHost {
    /// Writes the plates and draws the coins, where the towns' names have left room.
    pub(super) fn draw_signs(&self, frame: &mut Frame, mut taken: Vec<[i64; 4]>) {
        if self.goal().is_none() {
            return;
        }
        let lens = if self.in_perspective() {
            self.lens
        } else {
            1.0
        };
        let per_unit = lens / self.core.view().world_per_px();
        let away = |reach: f64| (AWAY + reach * per_unit).min(MOST_AWAY).round() as i64;
        let pixel = |at: WorldPoint| {
            let (x, y) = self.sign_at(at)?;
            Some((x.round() as i64, y.round() as i64))
        };
        let skin = self.skin.as_deref();
        let near = self.core.view().zoom_level() > ZoomLevel::Overview;
        // From near, one who watches sees the train alone, and no name over it.
        let plates = near && self.near.is_none();
        let session = &self.session;
        for station in session.built_stations().iter().filter(|_| plates) {
            let named = (Names::Station, session.called(&station.label));
            let plate = pixel(station.at)
                .and_then(|at| Plate::of(frame, skin, named, at, away(STATION_REACH), &taken));
            if let Some(plate) = plate {
                plate.draw(frame);
                taken.push(plate.rect());
            }
        }
        // The train the window is on has its name, the others their number.
        let shown = self.player_train();
        let trains = self.session.trains();
        let waits = |id: usize| {
            let mut trains = trains.iter();
            trains.any(|train| train.id == id && train.waits_for_cars)
        };
        let own = self.train_ends().into_iter();
        let own = own.filter(|(id, _)| self.near.is_none_or(|one| one == Some(*id)));
        for (id, [head, back]) in own.filter(|(id, _)| rivals_train(*id).is_none()) {
            let words = if Some(id) == shown || self.near.is_some() {
                self.train_called(id)
            } else {
                let name = session.train_name(id);
                name.map_or_else(|| id.to_string(), str::to_string)
            };
            let words = match waits(id) {
                true => format!("{words} waits"),
                false => words,
            };
            let plate = pixel(head).and_then(|at| {
                let back = pixel(back).unwrap_or(at);
                let upright = (at.1 - back.1).abs() > (at.0 - back.0).abs();
                let named = (Names::Train { upright }, words.as_str());
                Plate::of(frame, skin, named, at, away(TRAIN_REACH), &taken)
            });
            // Named over other names where it must be, but not under the window's own words.
            // Seen from afar only the one train is: the others would cover the towns.
            let must = near || Some(id) == shown;
            let clear = |plate: &Plate| {
                let taken = if must { &self.captions } else { &taken };
                landmarks::has_room(plate.rect(), taken)
            };
            if let Some(plate) = plate.filter(clear) {
                plate.draw(frame);
                taken.push(plate.rect());
            }
        }
        let mut hung = Vec::new();
        if near && self.core.tool() == Tool::Select {
            let close = self.core.view().zoom_level() >= ZoomLevel::Game;
            let up = (COIN_UP.0 * per_unit + COIN_UP.1).round() as i64;
            // An overview has marks of its own.
            let coins = match self.overlook.is_some() || self.cargo_map.is_some() {
                true => Vec::new(),
                false => self.coins(),
            };
            for (works, at, coin) in coins {
                let spot = pixel(at).and_then(|at| coin_spot(at, up, close, &taken));
                if let Some(at) = spot {
                    landmarks::coin(frame, at, coin);
                    taken.push(landmarks::coin_rect(at));
                    hung.push((works, landmarks::coin_rect(at)));
                }
            }
        }
        *self.hung.borrow_mut() = hung;
    }

    /// The industry whose coin was drawn over a point of the ground.
    pub(super) fn coin_over(&self, at: WorldPoint) -> Option<usize> {
        let hung = self.hung.borrow();
        if hung.is_empty() {
            return None;
        }
        let (x, y) = self.sign_at(at)?;
        let (x, y) = (x.round() as i64, y.round() as i64);
        let over = |[left, top, w, h]: [i64; 4]| {
            (left..left + w).contains(&x) && (top..top + h).contains(&y)
        };
        Some(hung.iter().find(|(_, rect)| over(*rect))?.0)
    }

    /// Where each drawn train's head is, and a point of the train behind it. The window
    /// asks for them several times for a picture, so they are kept for the moment.
    pub(super) fn train_ends(&self) -> Vec<(usize, [WorldPoint; 2])> {
        let orders = self.session.orders().len();
        let now = (self.session.tick(), self.between.to_bits(), orders);
        let mut kept = self.ends.borrow_mut();
        if kept.0 != Some(now) {
            let ends = |drawn: &DrawnTrain| {
                let path = &drawn.train.movement.path;
                let pose = path.pose_at(drawn.distance);
                let (line, head, _) = train_placement(path, pose, &self.saved)?;
                let back = scene::point_along(&line, (head - TRAIN_BEHIND).max(0.0))?;
                Some((drawn.id, [scene::point_along(&line, head)?, back]))
            };
            let trains = self.drawn_trains();
            *kept = (Some(now), trains.iter().filter_map(ends).collect());
        }
        kept.1.clone()
    }

    /// The trains that broke down or crashed, by the numbers they are drawn with.
    pub(super) fn mishaps(&self) -> HashMap<usize, Trouble> {
        let own = self.session.trains();
        let others = self.session.rivals_trains();
        let own = own.iter().map(|status| (status.id, status));
        let others =
            (others.iter()).map(|(company, status)| (rivals_train_id(*company, status.id), status));
        let trouble = |(id, status): (usize, &TrainStatus)| Some((id, trouble_of(status)?));
        own.chain(others).filter_map(trouble).collect()
    }

    /// What their locomotives let out: the first model of each train.
    pub(super) fn smoke_of_mishaps(
        &self,
        models: &[ModelInput],
        mishaps: &HashMap<usize, Trouble>,
    ) -> TrainSmoke {
        let Some(assets) = self.assets.as_ref().filter(|_| !mishaps.is_empty()) else {
            return Vec::new();
        };
        let mut seen = HashSet::new();
        let mut all = Vec::new();
        for one in models {
            let scene::Beside::Train { id } = one.beside else {
                continue;
            };
            let Some(trouble) = mishaps.get(&id).filter(|_| seen.insert(id)) else {
                continue;
            };
            let smoke = world::mishap_on(one, &assets.kinds, *trouble == Trouble::Crashed);
            // It is no trail of the chimney's.
            all.extend(smoke.into_iter().map(|smoke| (MISHAP + id, smoke)));
        }
        all
    }

    /// The service towers at which trains stand now, and the water of each. What towers there
    /// are is asked once for `built`, as the card has it.
    pub(super) fn towers_that_serve(&self, built: BuiltKey) -> Vec<Pouring> {
        let trains = self.session.trains();
        let is_served = |id: usize| {
            let mut own = trains.iter().filter(|one| one.id == id);
            own.any(|one| one.haul.is_some_and(Haul::is_served))
        };
        if !trains
            .iter()
            .any(|one| one.haul.is_some_and(Haul::is_served))
        {
            return Vec::new();
        }
        let mut kept = self.towers.borrow_mut();
        if kept.0 != Some(built) {
            *kept = (Some(built), self.towers());
        }
        let towers = &kept.1;
        let nearest = |(id, [head, _]): (usize, [WorldPoint; 2])| {
            let away = |nth: &usize| distance(towers[*nth].0, head);
            let near = (0..towers.len()).filter(|nth| is_served(id) && away(nth) < AT_A_TOWER);
            near.min_by(|a, b| away(a).total_cmp(&away(b)))
        };
        let serving: BTreeSet<usize> = (self.train_ends().into_iter())
            .filter_map(nearest)
            .collect();
        serving.into_iter().map(|nth| towers[nth].clone()).collect()
    }

    /// All service towers, each with its water.
    fn towers(&self) -> Vec<Pouring> {
        let Some(assets) = &self.assets else {
            return Vec::new();
        };
        let types = self.building_types();
        let (models, terrain) = (&assets.buildings, self.terrain.as_ref());
        let mut towers = self.whole_input().footprints;
        towers.retain(|one| {
            let kind = types.get(&one.slot).copied().unwrap_or_default();
            kind.replace(' ', "").eq_ignore_ascii_case(TOWER)
        });
        let water = |tower: FootprintInput| {
            let at = tower.centre;
            let drawn = world::buildings(&[tower], &types, models, terrain, None);
            let of = |one: &ModelInput| {
                let fittings = models.fittings(&one.model);
                world::smoke_over(one, fittings.map_or(&[], |fittings| &fittings.pours))
            };
            (at, drawn.iter().flat_map(of).collect())
        };
        towers.into_iter().map(water).collect()
    }

    /// The trains as they are heard, those of other companies too.
    pub fn running(&self) -> Vec<Running> {
        let ends: HashMap<usize, [WorldPoint; 2]> = self.train_ends().into_iter().collect();
        let one = |id: usize, status: &TrainStatus| {
            let [head, _] = *ends.get(&id)?;
            let terrain = self.terrain.as_ref();
            let height = terrain.and_then(|all| raster3d::ground_at(all, head[0], head[1]));
            // How fast another company's goes is told by its movement, and so is one's own in a
            // game where locomotives do not differ in pull.
            let own = id == status.id;
            let pace = self.session.pace(id).filter(|_| own);
            let movement = status.drawn.map(|train| &train.movement);
            let (speed, top) = match (pace, movement) {
                (Some(pace), _) => (pace.speed, pace.top),
                (None, Some(movement)) => (movement.speed, movement.cruise),
                (None, None) => (0.0, 0.0),
            };
            Some(Running {
                id,
                locomotive: status.consist.locomotive.clone(),
                at: [head[0], height.unwrap_or(0.0), head[1]],
                speed,
                top,
                at_stop: status.work.is_some(),
                trouble: trouble_of(status),
            })
        };
        let own = self.session.trains();
        let others = self.session.rivals_trains();
        let own = own.iter().filter_map(|status| one(status.id, status));
        let others = (others.iter())
            .filter_map(|(company, status)| one(rivals_train_id(*company, status.id), status));
        own.chain(others).collect()
    }

    /// The buildings that sound, where they stand.
    pub fn sites(&self) -> Vec<Site> {
        let types = self.building_types();
        let input = self.whole_input();
        let sites = input.footprints.iter().filter_map(|one| {
            let [x, z] = one.centre;
            let terrain = self.terrain.as_ref();
            let height = terrain.and_then(|all| raster3d::ground_at(all, x, z));
            let at = [x, height.unwrap_or(0.0), z];
            Site::of(one.slot, types.get(&one.slot)?, at)
        });
        sites.collect()
    }

    /// With another one [`SessionHost::sites`] may be others.
    pub fn sites_key(&self) -> (usize, usize) {
        (self.session.buildings_moved(), self.session.orders().len())
    }

    /// The weather as the 3D view draws it, for the ear: a map from above has none.
    pub fn weather_heard(&self) -> Weather {
        let months = self.months_run().filter(|_| self.in_perspective());
        let rain = months.map_or(0.0, |months| self.glow.light(months, false).rain);
        let bolt = gpu3d::bolt(self.now_ms as f64 / 1_000.0);
        Weather {
            rain,
            bolt: bolt.filter(|_| rain > 0.9),
        }
    }

    /// What the map says of its cells; nothing without the original's files.
    pub fn land(&self) -> &Land {
        self.land.get_or_init(|| {
            let assets = self.assets.as_ref();
            assets.map_or_else(Land::default, |assets| assets.land())
        })
    }

    /// Where who listens is over the country. A game without a calendar stays at noon.
    pub fn heard_from(&self, ear: &Listener) -> Place {
        let ground = self.terrain.as_ref();
        let ground = ground.and_then(|all| raster3d::ground_at(all, ear.eye[0], ear.eye[2]));
        Place {
            ground: ground.unwrap_or(0.0),
            hour: self.months_run().map_or(12.0, |run| self.glow.hour(run)),
        }
    }

    /// What there is to be told of the game.
    pub fn story(&self) -> Story {
        let map = &self.session.world().map_name;
        Story {
            map: map.trim_end_matches(".gmp").to_string(),
            fresh: self.session.tick() == 0 && self.session.orders().is_empty(),
            ended: match self.session.outcome() {
                Outcome::Pending => None,
                Outcome::Medal { .. } => Some(Moment::Won),
                Outcome::Lost { .. } => Some(Moment::Lost),
            },
        }
    }

    /// Who hears them: the eye of the view, or a place over the middle of the map's.
    pub fn listener(&self) -> Listener {
        let sighted = self.camera().ok().and_then(|camera| camera.sighted());
        if let Some(sighted) = sighted {
            return Listener {
                eye: sighted.eye,
                right: sighted.right,
            };
        }
        // As high as an eye that sees as much.
        let view = self.core.view();
        let ([x, z], cell) = (view.centre(), f64::from(view.px_per_cell()));
        let high =
            f64::from(self.height) * raster3d::FOCAL_HEIGHTS * scene::CELL_UNITS as f64 / cell;
        Listener {
            eye: [x, high, z],
            right: [1.0, 0.0, 0.0],
        }
    }

    /// Where the company's trains are, for the radar, or those of others.
    pub(super) fn train_marks(&self, others: bool) -> Vec<WorldPoint> {
        let step = |at: f64| (at / MARK_STEP).round() * MARK_STEP;
        let ends = self.train_ends().into_iter();
        let ends = ends.filter(|(id, _)| rivals_train(*id).is_some() == others);
        ends.map(|(_, [head, _])| head.map(step)).collect()
    }
}

/// The orders, what others did, and the month: an industry can go as one begins.
pub(super) type HoldingsKey = (usize, usize, u32);

impl SessionHost {
    /// Track, stations and industry of the company's and of others, for the radar.
    pub(super) fn holdings(&self) -> Rc<Holdings> {
        let session = &self.session;
        let key = (
            session.orders().len(),
            session.changes_by_others(),
            session.month(),
        );
        let mut kept = self.holdings.borrow_mut();
        if let Some((at, holdings)) = kept.as_ref() {
            if *at == key {
                return Rc::clone(holdings);
            }
        }
        let others = session.others().iter();
        let lines = others.clone().flat_map(|one| &one.lines);
        let stations = others.clone().flat_map(|one| one.stations());
        let own = session.industries().into_iter();
        let holdings = Rc::new(Holdings {
            track: session.network().paths().to_vec(),
            works: (own.filter(|one| one.owned.is_some()))
                .map(|one| one.at)
                .collect(),
            others_track: lines.map(|line| line.points().to_vec()).collect(),
            others_stations: stations.map(|station| station.at).collect(),
            others_works: (others.flat_map(|one| &one.works))
                .map(|(at, _)| *at)
                .collect(),
        });
        *kept = Some((key, Rc::clone(&holdings)));
        holdings
    }
}

/// The trains' ends as they were last worked out, and for which tick, part of the next
/// and number of orders.
pub(super) type Ends = (Option<(u64, u64, usize)>, Vec<(usize, [WorldPoint; 2])>);

/// Where the coin of what is at a point hangs: over it, or where a name is there, beside
/// that or under it. A view from far away has one place for each, so that a town full of
/// industry does not become a heap of coins.
fn coin_spot((x, y): (i64, i64), up: i64, close: bool, taken: &[[i64; 4]]) -> Option<(i64, i64)> {
    let aside = [0, 16, -16, 32, -32];
    let spots = aside.iter().flat_map(|across| {
        let x = x + across;
        [(x, y - up), (x, y + up / 2)]
    });
    let mut spots = spots.take(if close { 2 * aside.len() } else { 1 });
    spots.find(|at| landmarks::has_room(landmarks::coin_rect(*at), taken))
}
