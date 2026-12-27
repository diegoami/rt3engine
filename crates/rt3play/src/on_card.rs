//! The 3D view on the graphics card (decision 0010): what the host has of the
//! world, laid out for [`gpu3d::Card`] and given to it only when it changes.
//!
//! A view that moves or turns gives the card nothing but the camera. What
//! stands still is laid out round a place, as far as it can be seen from near
//! it, and again when the view has left that place, or when something is built.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

use client_core::scene::{
    PlayerPathInput, Scene, SceneInput, TerrainLayer, CELL_UNITS, FIXED_PER_UNIT,
};
use client_core::view::ViewState;
use client_core::WorldPoint;
use gpu3d::{Card, Country, Line, Still};
use raster2d::{Frame, Rgb};
use raster3d::{Camera3, Grove, Laid, Painted, Planted};

use crate::world::{Cleared, Round, Sight};
use crate::{overlay, text, SessionHost};

/// Trees are drawn as far off as they are so many pixels high, and what is
/// this high is one.
const TREE_PIXELS: f64 = 3.0;
const TREE_HEIGHT: f64 = 25.0;
/// The least the view moves before things are laid out again, and the least far
/// that track is laid out, in world units.
const LEAST_MOVE: f64 = 500.0;
const LEAST_REACH: f64 = 8000.0;

/// What changes the things that stand still, but for the view: the orders, the
/// month and what others built.
pub(crate) type BuiltKey = (usize, u32, usize);

/// What changes the track beside that: the track being drawn, and what of it a
/// watcher is not shown yet.
pub(crate) type LaidKey = (Option<Vec<WorldPoint>>, Vec<Vec<WorldPoint>>);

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

/// The world as the host has it.
pub(crate) struct World<'a> {
    pub terrain: Option<&'a TerrainLayer>,
    pub country: &'a dyn Fn() -> Country,
    pub ground: Option<&'a Painted>,
    pub grove: Option<&'a Grove>,
    /// The colours of a cargo's map, and which map it is: 0 for none.
    pub colours: (&'a dyn Fn() -> Vec<Rgb>, u64),
    pub borders: &'a [[WorldPoint; 2]],
    /// What stands still, as far as a sight has it, and what it was made of: all
    /// but the track, and the track with its bridges.
    pub still: &'a dyn Fn(Sight) -> (Scene, SceneInput),
    pub track: &'a dyn Fn(Sight) -> (Scene, SceneInput),
    /// The trains now, on this track.
    pub trains: &'a dyn Fn(&[PlayerPathInput]) -> Scene,
}

/// A card and what it was given.
struct Given {
    card: Card,
    /// The ground of the map, and the borders on it.
    map: Option<Vec<Line>>,
    /// The trees that stand, for all that is built.
    trees: Option<(BuiltKey, Vec<Planted>)>,
    still: Option<(BuiltKey, u64, Near)>,
    /// Which map of a cargo the ground is coloured by.
    coloured: u64,
    laid: Option<(BuiltKey, LaidKey, Near)>,
    track: Vec<PlayerPathInput>,
}

/// Who draws the 3D view, as the player asks for it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Renderer {
    /// The processor, as ever.
    #[default]
    Cpu,
    /// The graphics card, and the processor where there is none.
    Gpu,
    /// The graphics card's way, by a program that acts as a card if need be:
    /// slow, for tests and trials.
    Software,
}

impl std::str::FromStr for Renderer {
    type Err = String;

    fn from_str(name: &str) -> Result<Renderer, String> {
        match name {
            "cpu" => Ok(Renderer::Cpu),
            "gpu" => Ok(Renderer::Gpu),
            "software" => Ok(Renderer::Software),
            _ => Err("--renderer is cpu or gpu".to_string()),
        }
    }
}

impl Renderer {
    /// Gives `host` a card to draw on where one is asked for and it has none, and
    /// says what came of it in a line; nothing for the processor.
    pub fn draw(self, host: &mut SessionHost) -> Option<String> {
        let which = match self {
            Renderer::Cpu => return None,
            Renderer::Gpu => gpu3d::Which::Real,
            Renderer::Software => gpu3d::Which::Any,
        };
        if let Some(name) = host.card_name() {
            return Some(format!("the 3D view is drawn on {name}"));
        }
        Some(match Card::find(which) {
            Ok(card) => {
                let line = format!("the 3D view is drawn on {}", card.name());
                host.draw_on(card);
                line
            }
            Err(why) => format!("the 3D view is drawn by the processor: {why}"),
        })
    }
}

/// How long the last pictures took: a line for the corner of the world.
#[derive(Debug, Default)]
pub struct Times {
    /// Of the world and of the whole picture, in milliseconds.
    taken: VecDeque<[f64; 2]>,
}

/// So many pictures are told of together, and the line is written anew after
/// so many.
const TOLD: usize = 60;
const ANEW: usize = 15;

impl Times {
    /// Keeps the times of a picture. Now and then there is a new line: the
    /// middle one of the last pictures, and the longest.
    pub fn add(&mut self, world: Duration, whole: Duration) {
        if self.taken.len() == TOLD {
            self.taken.pop_front();
        }
        let both = [world, whole].map(|time| time.as_secs_f64() * 1000.0);
        self.taken.push_back(both);
    }

    /// The line for pictures of the world this large, drawn by `card` or by the
    /// processor.
    pub fn line(&self, card: Option<&str>, (width, height): (u32, u32)) -> String {
        let sorted = |which: usize| {
            let mut all: Vec<f64> = self.taken.iter().map(|both| both[which]).collect();
            all.sort_by(f64::total_cmp);
            all
        };
        let (world, whole) = (sorted(0), sorted(1));
        let middle = |all: &[f64]| all.get(all.len() / 2).copied().unwrap_or(0.0);
        format!(
            "{}  {width}x{height}  world {:.1} ms  picture {:.1} ms  longest {:.1} ms",
            card.unwrap_or("processor"),
            middle(&world),
            middle(&whole),
            whole.last().copied().unwrap_or(0.0),
        )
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

    /// After a picture: when it was begun, and when its world was done.
    pub fn drawn(&mut self, host: &mut SessionHost, began: Instant, world: Instant) {
        if !self.shown {
            return;
        }
        self.times.add(world - began, began.elapsed());
        if self.since == 0 {
            let line = self.times.line(host.card_name().as_deref(), host.size());
            host.set_corner(Some(line));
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
}

impl OnCard {
    pub fn with(card: Card) -> OnCard {
        OnCard {
            draws: Cell::new(true),
            name: Some(card.name().to_string()),
            failure: RefCell::default(),
            given: RefCell::new(Some(Given {
                card,
                map: None,
                trees: None,
                still: None,
                coloured: 0,
                laid: None,
                track: Vec::new(),
            })),
        }
    }

    /// The same card for another game.
    pub fn for_another_map(self) -> OnCard {
        if let Some(given) = self.given.borrow_mut().as_mut() {
            (given.map, given.trees, given.still) = (None, None, None);
            given.laid = None;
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
        let mut given = self.given.borrow_mut();
        let drawn = given.as_mut()?.frame(world, key, near, camera);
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
                self.card.country(terrain, &(world.country)())?;
            }
            self.map = Some(lines(world));
            (self.still, self.laid) = (None, None);
            self.coloured = 0;
        }
        let (colours, turn) = world.colours;
        if self.coloured != turn {
            self.card.colour(&colours())?;
            self.coloured = turn;
        }
        let (built, laid) = key;
        // No tree stands in the way of a map's colours.
        let now = (built, turn, near);
        if self.still != Some(now) {
            self.stand(world, built, near)?;
            self.still = Some(now);
        }
        let now = (built, laid, near);
        if self.laid.as_ref() != Some(&now) {
            let (scene, input) = (world.track)(Sight::round(near.round()));
            let around = near.camera().ok_or("a view without a camera")?;
            let solids = raster3d::solids(&scene, Laid::Track, world.terrain, &around);
            self.card.lay(&scene, &solids)?;
            self.track = input.player_track;
            self.laid = Some(now);
        }
        let trains = (world.trains)(&self.track);
        let solids = raster3d::solids(&trains, Laid::Boxes, world.terrain, camera);
        self.card.draw(camera, &trains, &solids)
    }

    fn stand(&mut self, world: &World, built: BuiltKey, near: Near) -> Result<(), String> {
        let round = near.round();
        let (scene, input) = (world.still)(Sight::round(round));
        // Boxes lie the same way for every camera.
        let solids = match near.camera() {
            Some(around) => raster3d::solids(&scene, Laid::Boxes, world.terrain, &around),
            None => Vec::new(),
        };
        let mut kinds: &[_] = &[];
        let mut trees = Vec::new();
        if let Some(grove) = world.grove {
            kinds = grove.kinds();
            if self.trees.as_ref().is_none_or(|(key, _)| *key != built) {
                let standing = standing(grove, world.ground, &Cleared::of(&input));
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
        self.card.stand(&Still {
            scene: &scene,
            solids: &solids,
            kinds,
            trees: &trees,
            lines: self.map.as_deref().unwrap_or_default(),
        })
    }
}

fn foot(tree: &Planted) -> WorldPoint {
    [tree.foot[0], tree.foot[2]].map(|at| at as f64 / FIXED_PER_UNIT as f64)
}

/// The trees that nothing has been built in place of, and that stand in no water.
fn standing(grove: &Grove, ground: Option<&Painted>, cleared: &Cleared) -> Vec<Planted> {
    let stands = |tree: &&Planted| {
        let at = foot(tree);
        !ground.is_some_and(|ground| ground.wet_at(at)) && !cleared.has(at)
    };
    grove.trees().filter(stands).copied().collect()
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

/// Writes a line in the upper right corner of the world.
pub(crate) fn write_corner(frame: &mut Frame, line: &str) {
    let scale = if frame.height >= 900 { 2 } else { 1 };
    let (wide, right) = (text::width(line, scale), i64::from(frame.width));
    let (x, y) = ((right - wide - 8 * scale).max(0), 4 * scale);
    let back = [x - 3 * scale, y - 3 * scale, wide + 6 * scale, 13 * scale];
    text::rect(frame, back[0], back[1], back[2], back[3], [24, 24, 28]);
    text::draw(frame, line, x, y, scale, [240, 240, 220], right);
}
