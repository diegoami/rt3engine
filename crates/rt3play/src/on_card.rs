//! The 3D view on the graphics card (decision 0010): what the host has of the
//! world, laid out for [`gpu3d::Card`] and given to it only when it changes.
//!
//! A view that moves or turns gives the card nothing but the camera. What
//! stands still is laid out round a place, as far as it can be seen from near
//! it, and again when the view has left that place, or when something is built.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

use client_core::scene::{
    PlayerPathInput, Scene, SceneInput, TerrainLayer, CELL_UNITS, FIXED_PER_UNIT,
};
use client_core::view::ViewState;
use client_core::WorldPoint;
use gpu3d::{Card, Country, Line, Still};
use raster2d::{Frame, Rgb};
use raster3d::{Camera3, Grove, Laid, Planted};

use crate::assets::TrackArt;
use crate::world::{self, Cleared, Round, Sight, Working};
use crate::{overlay, text, SessionHost};

/// Trees are drawn as far off as they are so many pixels high, and what is
/// this high is one.
const TREE_PIXELS: f64 = 1.5;
const TREE_HEIGHT: f64 = 25.0;
/// The least the view moves before things are laid out again, and the least far
/// that track is laid out, in world units.
const LEAST_MOVE: f64 = 500.0;
const LEAST_REACH: f64 = 8000.0;

/// What changes the things that stand still, but for the view: the orders, the
/// month and what others built.
pub(crate) type BuiltKey = (usize, u32, usize);

/// What changes the track beside that: the track being drawn, what of it a watcher is not
/// shown yet, whether some is laid, and which overview is open.
pub(crate) type LaidKey = (Option<Vec<WorldPoint>>, Vec<Vec<WorldPoint>>, bool, u64);

/// How each part of the track is tinted.
pub(crate) type Tinted<'a> = Box<dyn Fn(&raster3d::Stretch) -> Option<Rgb> + 'a>;

/// What the trains were given for: the moment, the railway, the overview and the place.
type MovedKey = ((u64, u64), (BuiltKey, u64), Near);

/// The place that things are laid out round.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Near {
    middle: WorldPoint,
    /// Pixels a cell in the middle of the picture.
    detail: f64,
    /// How far the eye is from the middle of the view, and how far the view
    /// goes before things are laid out again.
    away: f64,
    step: f64,
    focal: f64,
    size: (u32, u32),
}

impl Near {
    pub fn of(view: &ViewState, camera: &Camera3) -> Near {
        let focal = raster3d::FOCAL_HEIGHTS * f64::from(camera.height());
        // The scale in steps of the square root of two, each for all that is not
        // so far from it: a flight does not have things laid out for each picture.
        let halves = (camera.scale() * CELL_UNITS as f64).log2() * 2.0;
        let detail = ((halves + 1e-6).floor() / 2.0).exp2();
        let away = focal * CELL_UNITS as f64 / detail;
        let step = (away / 2.0).max(LEAST_MOVE);
        Near {
            middle: view.centre().map(|at| (at / step).round() * step),
            detail,
            away,
            step,
            focal,
            size: (camera.width(), camera.height()),
        }
    }

    fn round(&self) -> Round {
        Round {
            middle: self.middle,
            within: self.away + self.step,
            nearest: self.away / 3.0,
            focal: self.focal,
        }
    }

    /// The camera that track is laid out for.
    fn camera(&self) -> Option<Camera3> {
        let view = ViewState::at(self.middle, 1)?;
        let camera = Camera3::of(&view, self.size.0, self.size.1).ok()?;
        let reach = (8.0 * self.away).max(LEAST_REACH) + self.step;
        Some(camera.with_lens(self.detail, None).reaching(reach))
    }
}

/// The clock that smoke goes by: it runs while the game does, at one pace whatever the
/// game's, and stands in a pause, as the original's smoke.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Wind {
    ms: u64,
    /// The game's moment when it last ran.
    moment: (u64, u64),
}

/// After a longer wait than this smoke does not leap.
const LEAP_MS: u64 = 250;

impl Wind {
    /// So many milliseconds have passed, and the game is at this moment.
    pub fn pass(&mut self, ms: u64, moment: (u64, u64)) {
        if self.moment != moment {
            self.ms += ms.min(LEAP_MS);
            self.moment = moment;
        }
    }

    pub fn seconds(&self) -> f64 {
        self.ms as f64 / 1000.0
    }
}

/// The minutes that the works of buildings go by: the game's, but no faster than they can.
/// The original takes one step a picture at the most, of some sixty minutes.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Shift {
    minutes: f64,
    /// The game's minute when it last went on.
    game: Option<f64>,
}

/// Declared: thirty pictures a second.
const MINUTES_A_SECOND: f64 = 1800.0;

impl Shift {
    /// So many milliseconds have passed, and the game is at this minute.
    pub fn pass(&mut self, ms: u64, game: f64) {
        let passed = game - self.game.unwrap_or(game);
        let most = ms.min(LEAP_MS) as f64 / 1000.0 * MINUTES_A_SECOND;
        self.minutes += passed.clamp(0.0, most);
        self.game = Some(game);
    }

    pub fn minutes(&self) -> f64 {
        self.minutes
    }
}

/// The light as it is shown. It goes by how long the game has run, and where the game leaps,
/// by a year as it may for a watcher, the light glides after it.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Glow {
    /// The months that it stands at.
    at: Option<f64>,
    /// The hour that it is held at.
    stays: Option<u32>,
    /// How much brighter nights are than they were, 0 to 1.
    brighter: f64,
    /// The grade of weather that it stands at, and the one that is held.
    weather: Option<f64>,
    held: Option<f64>,
    /// When in its round the game's spell of storms begins, in months.
    pub spell: f64,
    /// The grade of the game's own weather now, where it has one that slows trains.
    pub own: Option<f64>,
}

/// So many months of light pass in a second, at the most.
const MONTHS_A_SECOND: f64 = 12.0;
const NOON: f64 = 6.5;
/// And so many grades of weather.
const GRADES_A_SECOND: f64 = 4.0;

impl Glow {
    /// Holds the light at an hour, makes nights brighter, and holds a grade of weather.
    pub fn set(&mut self, hour: Option<u32>, brighter: f64, held: Option<f64>) {
        (self.stays, self.brighter, self.held) = (hour, brighter, held);
    }

    fn sky(&self, months: f64) -> f64 {
        let spell = || gpu3d::daylight::weather(months, self.spell);
        self.held.or(self.own).unwrap_or_else(spell)
    }

    /// So many milliseconds have passed, and the game has run for so many months.
    pub fn pass(&mut self, ms: u64, months: f64) {
        let to = self.goal(months);
        let day = gpu3d::daylight::MONTHS as f64;
        // The nearer way round, for what is a day off is the same light.
        let left = (to - self.at.unwrap_or(to)).rem_euclid(day);
        let left = if left > day / 2.0 { left - day } else { left };
        let seconds = ms.min(LEAP_MS) as f64 / 1000.0;
        let most = MONTHS_A_SECOND * seconds;
        self.at = Some(to - left + left.clamp(-most, most));
        let sky = self.sky(months);
        let (now, most) = (self.weather.unwrap_or(sky), GRADES_A_SECOND * seconds);
        self.weather = Some(now + (sky - now).clamp(-most, most));
    }

    /// How far it is from where it should be, in hundredths of a month; 0 once it is there.
    pub fn behind(&self, months: f64) -> i64 {
        let left = self.at.map_or(0.0, |at| self.goal(months) - at);
        let sky = self.sky(months);
        let clouds = self.weather.map_or(0.0, |now| (sky - now).abs());
        // The two are no less than one together where either lacks something.
        (left.abs() * 100.0).round() as i64 + (clouds * 100.0).round() as i64
    }

    /// The light now. Who lays track or places a building has to see slopes and shores, and
    /// has the nights as bright as they are made for anyone.
    pub fn light(&self, months: f64, builds: bool) -> gpu3d::Daylight {
        let light = gpu3d::Daylight::after(self.at.unwrap_or(self.goal(months)));
        let brighter = if builds { 1.0 } else { self.brighter };
        light.with(brighter, self.weather.unwrap_or(self.sky(months)))
    }

    /// The hour of the day of that light: it is noon in the middle of the sixth month, and a
    /// day has as many hours as its round has months.
    pub fn hour(&self, months: f64) -> f64 {
        let at = self.at.unwrap_or(self.goal(months));
        (at - NOON + 12.0).rem_euclid(24.0)
    }

    fn goal(&self, months: f64) -> f64 {
        match self.stays {
            Some(hour) => NOON + f64::from(hour) - 12.0,
            None => months,
        }
    }
}

/// How fast the smoke's places go, by the smoke's clock, so that a puff stays where it was
/// let out while its engine goes on.
#[derive(Debug, Default)]
struct Trails(HashMap<(usize, usize), Going>);

#[derive(Debug, Clone, Copy)]
struct Going {
    at: WorldPoint,
    when: f64,
    speed: WorldPoint,
}

/// A trail is no longer than this, in world units, however fast the game goes; and what is
/// farther from its last place was put there.
const LONGEST_TRAIL: f64 = 150.0;
const PUT_THERE: f64 = 1000.0;

impl Trails {
    fn of(&mut self, smoke: TrainSmoke, now: f64) -> Vec<gpu3d::Smoke> {
        let mut going = HashMap::new();
        let mut counted = HashMap::new();
        let mut all = Vec::with_capacity(smoke.len());
        for (id, mut one) in smoke {
            let nth = counted.entry(id).or_insert(0);
            let key = (id, *nth);
            *nth += 1;
            let at = [one.at[0], one.at[2]];
            let mut speed = [0.0; 2];
            let mut when = now;
            if let Some(before) = self.0.get(&key) {
                let by = [0, 1].map(|axis| at[axis] - before.at[axis]);
                let passed = now - before.when;
                if by[0].hypot(by[1]) < PUT_THERE {
                    // It takes a quarter of a second or so to go another way.
                    let share = (passed * 4.0).clamp(0.0, 1.0);
                    speed = [0, 1].map(|axis| {
                        let now = by[axis] / passed.max(1e-3);
                        before.speed[axis] + (now - before.speed[axis]) * share
                    });
                }
                if passed <= 0.0 {
                    (speed, when) = (before.speed, before.when);
                }
            }
            let long = (speed[0].hypot(speed[1]) * one.life).max(1e-9);
            let much = one.life * (LONGEST_TRAIL / long).min(1.0);
            one.drift = speed.map(|part| -part * much);
            going.insert(key, Going { at, when, speed });
            // An engine that stands gives no sparks.
            let stands = speed[0].hypot(speed[1]) < 1.0;
            if !matches!(one.picture, gpu3d::Puff::Spark(_)) || !stands {
                all.push(one);
            }
        }
        self.0 = going;
        all
    }
}

/// The world as the host has it.
pub(crate) struct World<'a> {
    pub terrain: Option<&'a TerrainLayer>,
    /// The corners of the ground that were made flat since it was read, in their order.
    pub levelled: &'a [usize],
    pub track_art: Option<&'a TrackArt>,
    pub country: &'a dyn Fn() -> Country,
    pub grove: Option<&'a Grove>,
    /// What stands on the fields of farms.
    pub crops: &'a dyn Fn() -> Vec<Planted>,
    /// Of the clock that the sea goes by.
    pub seconds: f64,
    /// Its light, where the game has a calendar.
    pub light: Option<gpu3d::Daylight>,
    /// Of the clock that smoke goes by, which stands while the game does.
    pub blown: f64,
    /// The minutes that the works of buildings go by.
    pub worked: f64,
    /// The colours of a cargo's map, and which map it is: 0 for none.
    pub colours: (&'a dyn Fn() -> Vec<Rgb>, u64),
    pub borders: &'a [[WorldPoint; 2]],
    /// What stands still, as far as a sight has it, with all that is built;
    /// and the track with its bridges, of which what is raised is kept for the trains.
    pub still: &'a dyn Fn(Sight) -> Made<Standing>,
    /// How track is tinted, while it is.
    pub tints: Option<&'a dyn Fn() -> Tinted<'a>>,
    /// Which overview is open over a plain world: 0 for none.
    pub plain: u64,
    pub track: &'a dyn Fn(Sight) -> Made<(Vec<PlayerPathInput>, Vec<raster3d::Strip>)>,
    /// Where the earth is worn, everywhere on the map.
    pub worn: &'a dyn Fn() -> Vec<gpu3d::Worn>,
    /// The trains now, on this track and as far as a sight has them, and the moment: while
    /// it is the same, so are they.
    /// With the smoke of each train by its number, and the lamps of all.
    pub trains: &'a dyn Fn(&[PlayerPathInput], Sight) -> Made<OnTrains>,
    /// The service towers at which trains stand now, and the water of each.
    pub served: &'a dyn Fn() -> Vec<(WorldPoint, Vec<gpu3d::Smoke>)>,
    pub when: (u64, u64),
}

/// What there is with what stands still: all that is built, and what is about it.
pub(crate) struct Standing {
    pub built: SceneInput,
    pub parts: Vec<Working>,
    pub smoke: Vec<gpu3d::Smoke>,
    pub lamps: Vec<gpu3d::Lamp>,
}

/// Smoke, each with the number of the train it is of.
pub(crate) type TrainSmoke = Vec<(usize, gpu3d::Smoke)>;

/// What is about the trains: their smoke and their lamps.
pub(crate) type OnTrains = (TrainSmoke, Vec<gpu3d::Lamp>);

/// What is made for the card: the scene of what no model stands for, and the models.
pub(crate) struct Made<T> {
    pub scene: Scene,
    pub things: Vec<gpu3d::Thing>,
    pub rest: T,
}

/// A card and what it was given.
struct Given {
    card: Card,
    /// The ground of the map, and the borders on it.
    map: Option<Vec<Line>>,
    /// The trees that stand, for all that is built.
    trees: Option<(BuiltKey, Vec<Planted>)>,
    still: Option<(BuiltKey, (u64, bool, u64), Near)>,
    /// The squares that are in a stream.
    wet: HashSet<[i64; 2]>,
    /// Where the earth is worn, for all that is built.
    worn: Option<(BuiltKey, Vec<gpu3d::Worn>)>,
    /// The parts of buildings that move, and the minutes they were last put at.
    working: Vec<Working>,
    worked: Option<f64>,
    /// The towers that serve a train, how far the arm of each has swung, 0 to 1, by its place,
    /// and when that was.
    served: Vec<(WorldPoint, Vec<gpu3d::Smoke>)>,
    swung: Vec<(WorldPoint, f64)>,
    swung_at: Option<f64>,
    /// What the trains let out and light, without that water.
    puffed: (Vec<gpu3d::Smoke>, Vec<gpu3d::Lamp>),
    trails: Trails,
    /// Which map of a cargo the ground is coloured by.
    coloured: u64,
    /// How many of the corners made flat the card has.
    raised: usize,
    laid: Option<(BuiltKey, LaidKey, Near)>,
    track: Vec<PlayerPathInput>,
    /// For what the trains were given.
    moved: Option<MovedKey>,
}

/// Where the time of a picture went, part after part.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Parts {
    /// Laying out what stands and what moves.
    pub laid: Duration,
    pub card: gpu3d::Spent,
    /// Names, signs and previews over the world.
    pub names: Duration,
    /// The window's panels, and the picture as the window wants it.
    pub panels: Duration,
    /// Putting the picture before it on the screen.
    pub shown: Duration,
}

impl Parts {
    /// The world's picture.
    fn world(&self) -> Duration {
        self.laid + self.card.told + self.card.waited + self.card.copied + self.names
    }
}

/// How long the last pictures took: two lines for the corner of the world.
#[derive(Debug, Default)]
pub struct Times {
    taken: VecDeque<Parts>,
}

/// So many pictures are told of together, and the lines are written anew after
/// so many.
const TOLD: usize = 60;
const ANEW: usize = 15;

impl Times {
    /// Keeps the times of a picture. Now and then there are new lines: the
    /// middle one of the last pictures for each part, and the longest.
    pub fn add(&mut self, parts: Parts) {
        if self.taken.len() == TOLD {
            self.taken.pop_front();
        }
        self.taken.push_back(parts);
    }

    /// The lines for pictures of the world this large, drawn by `card` or by the
    /// processor.
    pub fn lines(&self, card: Option<&str>, (width, height): (u32, u32)) -> String {
        let sorted = |of: &dyn Fn(&Parts) -> Duration| {
            let mut all: Vec<f64> = (self.taken.iter())
                .map(|parts| of(parts).as_secs_f64() * 1000.0)
                .collect();
            all.sort_by(f64::total_cmp);
            all
        };
        let middle = |of: &dyn Fn(&Parts) -> Duration| {
            let all = sorted(of);
            all.get(all.len() / 2).copied().unwrap_or(0.0)
        };
        let whole = |parts: &Parts| parts.world() + parts.panels;
        let mut lines = format!(
            "{}  {width}x{height}  world {:.1} ms  picture {:.1} ms  longest {:.1} ms\n",
            card.unwrap_or("processor"),
            middle(&Parts::world),
            middle(&whole),
            sorted(&whole).last().copied().unwrap_or(0.0),
        );
        if card.is_some() {
            // What a card cannot say is no part of the line.
            let known = |name: &str, of: &dyn Fn(&gpu3d::Spent) -> Option<Duration>| {
                let any = self.taken.iter().any(|parts| of(&parts.card).is_some());
                any.then(|| {
                    let time = middle(&|parts| of(&parts.card).unwrap_or_default());
                    format!("{name}{time:.1}")
                })
            };
            let works = [
                known("", &|spent| spent.card),
                known("shadows ", &|spent| spent.shadows),
                known("trees ", &|spent| spent.trees),
            ];
            let mut works = works.into_iter().flatten().collect::<Vec<_>>().join(", ");
            if works.is_empty() {
                works.push('?');
            }
            lines += &format!(
                "lay out {:.1}  tell {:.1}  wait {:.1} (card {works})  copy {:.1}  names {:.1}",
                middle(&|parts| parts.laid),
                middle(&|parts| parts.card.told),
                middle(&|parts| parts.card.waited),
                middle(&|parts| parts.card.copied),
                middle(&|parts| parts.names),
            );
        } else {
            lines += "world and names together";
        }
        lines += &format!(
            "  panels {:.1}  show {:.1}",
            middle(&|parts| parts.panels),
            middle(&|parts| parts.shown),
        );
        lines
    }
}

/// The line in the corner, when it is wanted, and what it is made of.
#[derive(Debug, Default)]
pub struct Meter {
    shown: bool,
    times: Times,
    since: usize,
}

impl Meter {
    pub fn new(shown: bool) -> Meter {
        Meter {
            shown,
            ..Meter::default()
        }
    }

    /// Shows the line, or takes it away.
    pub fn toggle(&mut self, host: &mut SessionHost) {
        *self = Meter::new(!self.shown);
        host.set_corner(None);
    }

    /// Whether it is wanted, and whether there is a line: a picture that differs
    /// by it alone is drawn, in a game that stands still too.
    pub fn shown(&self) -> [bool; 2] {
        [self.shown, !self.times.taken.is_empty()]
    }

    /// After a picture that was begun and whose world was done then, with how long the
    /// one before it took to be put on the screen.
    pub fn drawn(&mut self, host: &mut SessionHost, [began, world]: [Instant; 2], shown: Duration) {
        if !self.shown {
            return;
        }
        let (laid, card) = host.card_parts();
        let known = laid + card.told + card.waited + card.copied;
        self.times.add(Parts {
            laid,
            card,
            names: (world - began).saturating_sub(known),
            panels: world.elapsed(),
            shown,
        });
        if self.since == 0 {
            let lines = self.times.lines(host.card_name().as_deref(), host.size());
            host.set_corner(Some(lines));
        }
        self.since = (self.since + 1) % ANEW;
    }
}

/// The card of a host, or none.
#[derive(Default)]
pub(crate) struct OnCard {
    given: RefCell<Option<Given>>,
    draws: Cell<bool>,
    name: Option<String>,
    failure: RefCell<Option<String>>,
    /// Of the last picture: laying it out, and what the card did.
    parts: Cell<(Duration, gpu3d::Spent)>,
}

impl OnCard {
    /// The trees so near to a point as the card has them.
    pub(crate) fn trees_near(&self, grove: &Grove, at: WorldPoint, reach: f64) -> Vec<Tree> {
        let given = self.given.borrow();
        let all = given.iter().filter_map(|given| given.trees.as_ref());
        // They stand by rows of the terrain's cells, the south first.
        let row = |north: f64| (north / CELL_UNITS as f64).floor();
        let [south, north] = [-reach, reach].map(|by| row(at[1] + by));
        let near = all.flat_map(|(_, trees)| {
            let first = trees.partition_point(|tree| row(foot(tree)[1]) < south);
            let last = trees.partition_point(|tree| row(foot(tree)[1]) <= north);
            &trees[first..last]
        });
        let near = near.filter(|tree| engine::track::distance(foot(tree), at) < reach);
        let near = near.filter_map(|tree| {
            let model = grove.kinds().get(usize::from(tree.model))?.as_ref()?;
            let (wide, high) = size(model);
            Some((foot(tree), wide, high))
        });
        near.collect()
    }

    pub fn with(card: Card) -> OnCard {
        OnCard {
            draws: Cell::new(true),
            name: Some(card.name().to_string()),
            failure: RefCell::default(),
            parts: Cell::default(),
            given: RefCell::new(Some(Given {
                card,
                map: None,
                trees: None,
                still: None,
                coloured: 0,
                raised: 0,
                laid: None,
                track: Vec::new(),
                moved: None,
                worn: None,
                working: Vec::new(),
                worked: None,
                served: Vec::new(),
                swung: Vec::new(),
                swung_at: None,
                puffed: Default::default(),
                wet: HashSet::new(),
                trails: Trails::default(),
            })),
        }
    }

    /// The same card for another game.
    pub fn for_another_map(self) -> OnCard {
        if let Some(given) = self.given.borrow_mut().as_mut() {
            (given.map, given.trees, given.still) = (None, None, None);
            (given.laid, given.moved) = (None, None);
        }
        self
    }

    /// Whether the 3D view is drawn on it.
    pub fn draws(&self) -> bool {
        self.draws.get()
    }

    pub fn name(&self) -> Option<String> {
        self.name.clone().filter(|_| self.draws())
    }

    /// How long laying out the last picture took, and what the card did for it.
    pub fn parts(&self) -> (Duration, gpu3d::Spent) {
        match self.draws() {
            true => self.parts.get(),
            false => Default::default(),
        }
    }

    /// Why it draws no more, once.
    pub fn failure(&self) -> Option<String> {
        self.failure.borrow_mut().take()
    }

    /// The world through a camera with a lens. A card that fails is let go of,
    /// and gives none.
    pub fn frame(
        &self,
        world: &World,
        key: (BuiltKey, LaidKey),
        near: Near,
        camera: &Camera3,
    ) -> Option<Frame> {
        let began = Instant::now();
        let mut given = self.given.borrow_mut();
        let drawn = given.as_mut()?.frame(world, key, near, camera);
        if let Some(given) = given.as_ref() {
            let spent = given.card.spent();
            let on_it = spent.told + spent.waited + spent.copied;
            self.parts
                .set((began.elapsed().saturating_sub(on_it), spent));
        }
        match drawn {
            Ok(frame) => Some(frame),
            Err(reason) => {
                self.failure.replace(Some(reason));
                self.draws.set(false);
                *given = None;
                None
            }
        }
    }
}

/// So many seconds the arm of a service tower takes to swing (by eye).
const SWINGS: f64 = 1.5;

/// Lets the arms of towers swing on, to those that serve a train and back, `passed` seconds
/// after the last time; with none before, they are there already. Whether one moved.
fn swing(swung: &mut Vec<(WorldPoint, f64)>, serves: &[WorldPoint], passed: Option<f64>) -> bool {
    for tower in serves {
        if !swung.iter().any(|(at, _)| at == tower) {
            swung.push((*tower, 0.0));
        }
    }
    // After a long pause it goes on from where it was.
    let far = passed.map_or(1.0, |passed| passed.clamp(0.0, 0.2) / SWINGS);
    let mut moved = false;
    for (at, share) in swung.iter_mut() {
        let way = if serves.contains(at) { far } else { -far };
        let now = (*share + way).clamp(0.0, 1.0);
        moved |= now != *share;
        *share = now;
    }
    swung.retain(|(at, share)| *share > 0.0 || serves.contains(at));
    moved
}

impl Given {
    fn frame(
        &mut self,
        world: &World,
        key: (BuiltKey, LaidKey),
        near: Near,
        camera: &Camera3,
    ) -> Result<Frame, String> {
        if self.map.is_none() {
            if let Some(terrain) = world.terrain {
                let country = (world.country)();
                self.wet = in_stream(&gpu3d::course(terrain, &country.rivers));
                self.card.country(terrain, &country)?;
            }
            self.raised = world.levelled.len();
            self.map = Some(lines(world));
            (self.still, self.laid, self.moved) = (None, None, None);
            self.swung.clear();
            self.swung_at = None;
            self.coloured = 0;
            self.worn = None;
        }
        if let Some(terrain) = world.terrain.filter(|_| world.levelled.len() > self.raised) {
            self.card.raise(terrain, &world.levelled[self.raised..])?;
            self.raised = world.levelled.len();
        }
        let (colours, turn) = world.colours;
        if self.coloured != turn {
            self.card.colour(&colours())?;
            self.coloured = turn;
        }
        let (built, laid) = key;
        if self.worn.as_ref().is_none_or(|(key, _)| *key != built) {
            let worn = (world.worn)();
            // The month is in the key, and most months nothing is built.
            if self.worn.as_ref().map_or(&[][..], |(_, old)| old) != worn {
                self.card.wear(&worn)?;
            }
            self.worn = Some((built, worn));
        }
        // No tree stands in the way of a map's colours, or of track where that is wanted.
        let now = (built, (turn, world.grove.is_some(), world.plain), near);
        if self.still != Some(now) {
            self.stand(world, built, near)?;
            self.still = Some(now);
        }
        let now = (built, laid, near);
        if self.laid.as_ref() != Some(&now) {
            let made = (world.track)(Sight::round(near.round()));
            let around = near.camera().ok_or("a view without a camera")?;
            let (solids, strips) = match world.track_art {
                Some(_) => {
                    let tints = world.tints.map(|tints| tints());
                    let tints = tints.as_ref().map(|tints| &**tints as raster3d::Tints);
                    raster3d::track_in_strips(&made.scene, world.terrain, &around, tints)
                }
                None => {
                    let what = Laid::Track;
                    let solids = raster3d::solids(&made.scene, what, world.terrain, &around);
                    (solids, Default::default())
                }
            };
            let mut things = made.things;
            things.extend(world.track_art.into_iter().flat_map(|art| {
                let stop = |stop: &raster3d::Stop| world::stop(stop, art);
                strips.stops.iter().filter_map(stop)
            }));
            self.card.lay(&things, &solids)?;
            // The wire is on the same sheet, and there is none without it.
            let (track, wires) = made.rest;
            let mut faces = strips.faces;
            faces.extend(
                world
                    .track_art
                    .into_iter()
                    .flat_map(|_| wires.iter().copied()),
            );
            self.card.rail(&faces)?;
            self.track = track;
            self.moved = None;
            self.laid = Some(now);
        }
        let now = (world.when, (built, world.plain), near);
        let moves = self.moved != Some(now);
        if moves {
            let made = (world.trains)(&self.track, Sight::round(near.round()));
            let solids = raster3d::solids(&made.scene, Laid::Boxes, world.terrain, camera);
            self.card.set_moving(&made.things, &solids)?;
            let (smoke, lamps) = made.rest;
            self.puffed = (self.trails.of(smoke, world.blown), lamps);
            self.served = (world.served)();
            self.moved = Some(now);
        }
        let serves: Vec<WorldPoint> = self.served.iter().map(|one| one.0).collect();
        let passed = self.swung_at.map(|at| world.seconds - at);
        self.swung_at = Some(world.seconds);
        let swings = swing(&mut self.swung, &serves, passed);
        if moves || swings {
            let mut smoke = self.puffed.0.clone();
            smoke.extend(self.water());
            self.card.trail(&smoke, &self.puffed.1)?;
        }
        if swings || self.worked != Some(world.worked) {
            let parts: Vec<_> = self
                .working
                .iter()
                .map(|one| one.now(world.worked, self.swung(one)))
                .collect();
            self.card.work(&parts)?;
            self.worked = Some(world.worked);
        }
        self.card.plainly(world.plain != 0);
        self.card.blow(world.blown);
        self.card.lit(world.light.unwrap_or_default());
        self.card.draw(camera, world.seconds)
    }

    /// How far the arm of a tower has swung.
    fn swung(&self, one: &Working) -> f64 {
        let at = one.swings_at();
        let known = self.swung.iter().find(|(tower, _)| Some(*tower) == at);
        known.map_or(0.0, |known| known.1)
    }

    /// The water of the towers whose arms are over the track.
    fn water(&self) -> impl Iterator<Item = gpu3d::Smoke> + '_ {
        let over = |at: &WorldPoint| self.swung.contains(&(*at, 1.0));
        let pours = self.served.iter().filter(move |(at, _)| over(at));
        pours.flat_map(|(_, water)| water.iter().copied())
    }

    fn stand(&mut self, world: &World, built: BuiltKey, near: Near) -> Result<(), String> {
        let round = near.round();
        let made = (world.still)(Sight::round(round));
        // Boxes lie the same way for every camera.
        let solids = match near.camera() {
            Some(around) => raster3d::solids(&made.scene, Laid::Boxes, world.terrain, &around),
            None => Vec::new(),
        };
        let mut kinds: &[_] = &[];
        let mut trees = Vec::new();
        if let Some(grove) = world.grove {
            kinds = grove.kinds();
            if self.trees.as_ref().is_none_or(|(key, _)| *key != built) {
                let cleared = Cleared::of(&made.rest.built);
                let standing = standing(grove, &self.wet, &cleared, (world.crops)());
                self.trees = Some((built, standing));
            }
            // Where one in the middle is too small there are none: a few alone
            // at the front would be specks.
            let middle = near.detail / CELL_UNITS as f64 * TREE_HEIGHT;
            if middle >= TREE_PIXELS {
                let shows = |tree: &&Planted| round.scale(foot(tree)) * TREE_HEIGHT >= TREE_PIXELS;
                let all = self.trees.iter().flat_map(|(_, trees)| trees);
                trees = all.filter(shows).copied().collect();
            }
        }
        (self.working, self.worked) = (made.rest.parts, None);
        self.card.stand(&Still {
            things: &made.things,
            solids: &solids,
            kinds,
            trees: &trees,
            smoke: &made.rest.smoke,
            lamps: &made.rest.lamps,
            lines: self.map.as_deref().unwrap_or_default(),
        })
    }
}

fn foot(tree: &Planted) -> WorldPoint {
    [tree.foot[0], tree.foot[2]].map(|at| at as f64 / FIXED_PER_UNIT as f64)
}

/// What can stand before something else: where it is, how far it reaches, and how high.
pub(crate) type Tree = (WorldPoint, f64, f64);

/// How far a tree of a model reaches to its sides, and how high.
fn size(model: &client_core::scene::Model) -> (f64, f64) {
    let most = |axis: usize| {
        let all = model.positions.iter().map(|at| at[axis].abs());
        all.max().unwrap_or(0) as f64 / FIXED_PER_UNIT as f64
    };
    // A model stands along its third axis.
    (most(0).max(most(1)), most(2))
}

/// The trees that nothing has been built in place of, and that stand in no water.
/// No tree stands so near to the middle of a stream, in world units, which goes by squares.
const IN_STREAM: f64 = 45.0;
const SQUARE: f64 = 15.0;

fn square(at: WorldPoint) -> [i64; 2] {
    at.map(|part| (part / SQUARE).floor() as i64)
}

/// The squares that are in a stream which runs through these points.
fn in_stream(course: &[WorldPoint]) -> HashSet<[i64; 2]> {
    let reach = (IN_STREAM / SQUARE).ceil() as i64;
    let about = |at: &WorldPoint| {
        let (at, [x, z]) = (*at, square(*at));
        let all =
            (-reach..=reach).flat_map(move |by| (-reach..=reach).map(move |on| [x + on, z + by]));
        all.filter(move |here| {
            let middle = here.map(|part| (part as f64 + 0.5) * SQUARE);
            (middle[0] - at[0]).hypot(middle[1] - at[1]) < IN_STREAM
        })
    };
    course.iter().flat_map(about).collect()
}

/// The trees that stand: the map says which are gone at water, but for some where a stream
/// is drawn.
fn standing(
    grove: &Grove,
    wet: &HashSet<[i64; 2]>,
    cleared: &Cleared,
    crops: Vec<Planted>,
) -> Vec<Planted> {
    let cell = |tree: &Planted| foot(tree).map(|at| (at / CELL_UNITS as f64).floor() as i64);
    let sown: HashSet<[i64; 2]> = crops.iter().map(cell).collect();
    let bare = |tree: &Planted| wet.contains(&square(foot(tree))) || cleared.has(foot(tree));
    let wild = grove.trees().filter(|tree| !sown.contains(&cell(tree)));
    let all = wild.chain(&crops);
    all.filter(|tree| !bare(tree)).copied().collect()
}

/// The borders in parts, each lying on the ground.
fn lines(world: &World) -> Vec<Line> {
    const PARTS: usize = 3;
    let Some(terrain) = world.terrain else {
        return Vec::new();
    };
    let mut lines = Vec::new();
    for [from, to] in world.borders {
        let at = |part: usize| {
            let share = part as f64 / PARTS as f64;
            let at = [0, 1].map(|axis| from[axis] + (to[axis] - from[axis]) * share);
            Some((at, raster3d::ground_at(terrain, at[0], at[1])?))
        };
        for part in 0..PARTS {
            if let (Some(a), Some(b)) = (at(part), at(part + 1)) {
                lines.push(Line {
                    ends: [a, b],
                    colour: overlay::BORDER,
                    share: overlay::BORDER_SHARE,
                });
            }
        }
    }
    lines
}

/// Writes lines in the upper right corner of the world.
pub(crate) fn write_corner(frame: &mut Frame, lines: &str, room: i64) {
    // The width is the same with the panels and without them.
    let scale = if frame.width >= 2400 { 2 } else { 1 };
    let right = i64::from(frame.width) - room;
    let wide = lines.lines().map(|line| text::width(line, scale));
    let wide = wide.max().unwrap_or(0);
    let (x, y) = ((right - wide - 8 * scale).max(0), 4 * scale);
    let high = lines.lines().count() as i64 * 11 * scale;
    let back = [
        x - 3 * scale,
        y - 3 * scale,
        wide + 6 * scale,
        high + 2 * scale,
    ];
    text::rect(frame, back[0], back[1], back[2], back[3], [24, 24, 28]);
    for (nth, line) in (0..).zip(lines.lines()) {
        let y = y + nth * 11 * scale;
        text::draw(frame, line, x, y, scale, [240, 240, 220], right);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoke_stands_in_a_pause_and_does_not_leap_after_a_wait() {
        let mut wind = Wind::default();
        wind.pass(16, (1, 0));
        wind.pass(16, (1, 5));
        assert_eq!(wind.seconds(), 0.032);
        // The game stands.
        wind.pass(9_000, (1, 5));
        assert_eq!(wind.seconds(), 0.032);
        wind.pass(9_000, (2, 0));
        assert_eq!(wind.seconds(), 0.282);
    }

    #[test]
    fn the_light_glides_after_a_leap_and_may_be_frozen_at_noon() {
        let mut glow = Glow::default();
        // A game that is opened has its light at once, and then goes along with it.
        glow.pass(16, 30.0);
        assert_eq!(glow.at, Some(30.0));
        glow.pass(16, 30.01);
        assert!((glow.at.unwrap() - 30.01).abs() < 1e-9);
        // A year at once: half a day of light, in a second.
        let mut steps = 0;
        while (glow.at.unwrap() - 42.01).abs() > 1e-9 {
            let before = glow.at.unwrap();
            glow.pass(50, 42.01);
            let by = (glow.at.unwrap() - before).rem_euclid(24.0);
            assert!(by.min(24.0 - by) < 0.61, "{by}");
            steps += 1;
            assert!(steps < 25, "{glow:?}");
        }
        assert!(steps > 15, "{steps}");
        // Two years on it is the same light.
        glow.pass(16, 66.01);
        assert!((glow.at.unwrap() - 66.01).abs() < 1e-9);
        glow.set(Some(12), 0.0, Some(0.0));
        for _ in 0..40 {
            glow.pass(50, 70.0);
        }
        assert_eq!(glow.light(70.0, false), gpu3d::Daylight::after(NOON));
        assert_eq!(glow.behind(70.0), 0);
        // Every hour can be held, and is the one that is told.
        for hour in 0..24 {
            glow.set(Some(hour), 0.0, Some(0.0));
            for _ in 0..40 {
                glow.pass(50, 70.0);
            }
            assert_eq!(glow.behind(70.0), 0);
            assert!((glow.hour(70.0) - f64::from(hour)).abs() < 1e-6, "{hour}");
        }
        glow.set(None, 0.0, None);
        assert!(glow.behind(70.0) != 0);
    }

    #[test]
    fn clouds_come_up_and_go_and_may_be_held() {
        let mut glow = Glow {
            spell: 5.0,
            ..Glow::default()
        };
        glow.pass(16, 2.0);
        assert_eq!(glow.light(2.0, false).rain, 0.0);
        // The game leaps into the storm: the clouds take two seconds to come up.
        glow.pass(200, 6.0);
        let light = glow.light(6.0, false);
        assert!(light.sunshine > 0.5 && light.rain == 0.0 && glow.behind(6.0) != 0);
        for _ in 0..10 {
            glow.pass(200, 6.0);
        }
        assert!(glow.light(6.0, false).rain == 1.0 && glow.behind(6.0) == 0);
        glow.set(None, 0.0, Some(0.0));
        assert!(glow.behind(6.0) != 0);
        for _ in 0..12 {
            glow.pass(200, 6.0);
        }
        assert_eq!(glow.light(6.0, false), gpu3d::Daylight::after(6.0));
    }

    #[test]
    fn a_towers_arm_swings_over_and_back() {
        let tower = [3.0, 4.0];
        let mut swung = Vec::new();
        assert!(swing(&mut swung, &[tower], None));
        assert_eq!(swung, [(tower, 1.0)], "already there in the first picture");
        assert!(!swing(&mut swung, &[tower], Some(0.1)));
        for _ in 0..7 {
            assert!(swing(&mut swung, &[], Some(0.2)));
        }
        assert!(swung[0].1 > 0.0 && swung[0].1 < 0.1);
        assert!(swing(&mut swung, &[], Some(9.0)));
        assert_eq!(swung, [], "back, and forgotten");
        assert!(swing(&mut swung, &[tower], Some(0.15)));
        assert!(
            (swung[0].1 - 0.1).abs() < 1e-9,
            "one that begins, begins at its place"
        );
    }

    #[test]
    fn a_puff_stays_where_its_engine_let_it_out() {
        let one = |x: f64| gpu3d::Smoke {
            at: [x, 20.0, 50.0],
            life: 1.5,
            puffs: 3,
            ..gpu3d::Smoke::default()
        };
        let mut trails = Trails::default();
        let mut drift = |x: f64, now: f64| trails.of(vec![(7, one(x))], now)[0].drift;
        assert_eq!(drift(0.0, 0.0), [0.0, 0.0]);
        // It goes 40 units in a second, for some seconds.
        let mut last = [0.0; 2];
        for step in 1..=60 {
            let now = f64::from(step) / 20.0;
            last = drift(40.0 * now, now);
        }
        assert!((last[0] + 60.0).abs() < 0.5 && last[1] == 0.0, "{last:?}");
        // The game is paused: the trail is as it was.
        assert_eq!(drift(120.0, 3.0), last);
        // It stands: the trail goes.
        for step in 1..=60 {
            last = drift(120.0, 3.0 + f64::from(step) / 20.0);
        }
        assert!(last[0].abs() < 0.5, "{last:?}");
        // Very fast is not longer than the longest, and put elsewhere is no trail.
        assert_eq!(drift(1000.0, 7.0), [-LONGEST_TRAIL, 0.0]);
        assert_eq!(drift(9000.0, 8.0), [0.0, 0.0]);
    }

    #[test]
    fn a_stream_is_as_wide_as_it_is_drawn() {
        let wet = in_stream(&[[1000.0, 2000.0], [1030.0, 2000.0]]);
        let has = |x: f64, z: f64| wet.contains(&square([x, z]));
        assert!(has(1000.0, 2000.0) && has(1015.0, 2030.0) && has(1030.0, 1965.0));
        assert!(!has(1015.0, 2070.0) && !has(1015.0, 1930.0) && !has(930.0, 2000.0));
        assert!(in_stream(&[]).is_empty());
    }

    #[test]
    fn the_line_tells_of_what_the_card_can_say() {
        let ms = |ms| Some(Duration::from_millis(ms));
        let mut spent = gpu3d::Spent::default();
        let line = |spent: gpu3d::Spent| {
            let mut times = Times::default();
            times.add(Parts {
                card: spent,
                ..Parts::default()
            });
            times.lines(Some("A card"), (100, 50))
        };
        assert!(line(spent).contains("(card ?)"), "{}", line(spent));
        spent.card = ms(5);
        assert!(line(spent).contains("(card 5.0)"), "{}", line(spent));
        (spent.shadows, spent.trees) = (ms(1), ms(2));
        assert!(line(spent).contains("(card 5.0, shadows 1.0, trees 2.0)"));
    }

    /// Wild trees make room for a field, and neither stands in a stream.
    #[test]
    fn a_field_takes_the_place_of_the_trees_in_its_cells() {
        let tree = |x: i64, z: i64, model| Planted {
            foot: [x, 0, z].map(|at| at * FIXED_PER_UNIT),
            model,
        };
        let wild = vec![
            tree(10, 10, 0),
            tree(80, 80, 0),
            tree(100, 10, 0),
            tree(500, 10, 0),
        ];
        let grove = Grove::new(vec![None, None], wild);
        let wet = in_stream(&[[500.0, 10.0]]);
        let crops = vec![tree(40, 40, 1), tree(510, 10, 1)];
        let cleared = Cleared::of(&Default::default());
        let all = standing(&grove, &wet, &cleared, crops);
        let feet: Vec<_> = all.iter().map(|one| (foot(one), one.model)).collect();
        assert_eq!(feet, [([100.0, 10.0], 0), ([40.0, 40.0], 1)]);
    }
}
