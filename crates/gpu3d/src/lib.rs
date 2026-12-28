//! The 3D view on the graphics card (decision 0010,
//! `docs/evidence/gpu3d-v1.md`): the same scene `raster3d` draws, seen through
//! a [`Camera3`] with a lens, drawn off screen and read back into a [`Frame`],
//! so that names, tags and previews go over it as over any other.
//!
//! What comes here is display alone. A picture is not the same to a bit on two
//! cards, so nothing is hashed; the golden pictures are `raster3d`'s.
//!
//! No call here panics for want of a card, or for what a driver does: it gives
//! the reason, and the caller draws with `raster3d` from then on.

mod air;
mod card;
pub mod daylight;
mod place;
mod river;
mod shore;

use std::rc::Rc;
use std::time::Duration;

use client_core::scene::{Model, ModelInput, Texture};
use client_core::WorldPoint;
use raster3d::Rgb;

pub use card::Card;
pub use raster3d::{Camera3, Frame};

/// Which cards will do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    /// A real one, in the processor or beside it.
    Real,
    /// A program that acts as one, too: slow, for tests and trials.
    Any,
}

/// The ground of a map as the original has it, for [`Card::country`].
#[derive(Debug, Clone, Default)]
pub struct Country {
    /// The map's own picture, RGBA with the north row first, and its side. Its
    /// fourth value says how little of the grain it takes.
    pub picture: Option<(usize, Vec<u8>)>,
    /// Which cells are a river's, each at the vertex it begins at.
    pub rivers: Vec<bool>,
    /// The cells where the map has no waves, in the same way.
    pub calm: Vec<bool>,
    /// What the ground is made finer with near the eye.
    pub grain: Option<Rc<Texture>>,
    pub clouds: Option<Rc<Texture>>,
    /// The pictures of a wave that breaks, eight by eight, one after the other.
    pub surf: Option<Rc<Texture>>,
    /// The pictures of a stream that flows, eight beside each other, each along it.
    pub stream: Option<Rc<Texture>>,
    /// The earth where the map is cut off.
    pub earth: Option<Rc<Texture>>,
    /// The unrest of the sea.
    pub ripple: Option<Rc<Texture>>,
    /// The original's sheet of rails, sleepers and gravel.
    pub track: Option<Rc<Texture>>,
    /// The original's sheet of particles: smoke in its first quarter, steam and a spark beside it.
    pub smoke: Option<Rc<Texture>>,
}

/// A tree: where it stands in the scene's fixed point, and which model it is.
pub use raster3d::Planted;

pub use air::{Lamp, Puff, Smoke, Worn, PUFFS};
pub use daylight::Daylight;
pub use river::course;

/// A model in its place, standing upright. The card has each model once, and is told only
/// where it stands and which way it faces.
#[derive(Debug, Clone)]
pub struct Thing {
    pub model: Rc<Model>,
    /// The place of its origin, `[x, height, z]` in world units.
    pub at: [f64; 3],
    /// Where its own `y` goes, over the ground; of any length but none.
    pub along: WorldPoint,
    /// Whether it is seen through, as a train that is taken aside is.
    pub sieve: bool,
}

impl Thing {
    /// A model as the scene's input places it.
    pub fn of(input: &ModelInput, sieve: bool) -> Thing {
        Thing {
            model: Rc::clone(&input.model),
            at: [input.at[0], input.base, input.at[1]],
            along: input.along,
            sieve,
        }
    }
}

/// What stands still in the world but for the track, for [`Card::stand`].
#[derive(Debug, Clone, Copy, Default)]
pub struct Still<'a> {
    pub things: &'a [Thing],
    pub parts: &'a [Part],
    pub solids: &'a [raster3d::Solid],
    /// The kinds of trees, and those that stand near enough to be seen.
    pub kinds: &'a [Option<Rc<Model>>],
    pub trees: &'a [Planted],
    pub smoke: &'a [Smoke],
    pub lamps: &'a [Lamp],
    pub lines: &'a [Line],
}

/// How a part of a building moves, over and over, about its own place in the model. The axes
/// are the model's: across, along and up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Motion {
    /// What it turns about.
    pub hub: [f32; 3],
    /// How far it turns in one round, in radians, and how far it goes.
    pub turn: [f32; 3],
    pub shift: [f32; 3],
    /// The seconds that takes, and those it rests at the end.
    pub going: f32,
    pub rest: f32,
    /// Whether it goes back the same way, or begins again.
    pub back: bool,
}

/// A part that moves, of a model in its place.
#[derive(Debug, Clone)]
pub struct Part {
    pub thing: Thing,
    pub motion: Motion,
}

/// Where the time of a picture went.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Spent {
    /// The processor getting what moves ready and telling the card what to do.
    pub told: Duration,
    /// Waiting for the card, from when it was told until the picture could be read.
    pub waited: Duration,
    /// Of that the card's own work, where it can say so.
    pub card: Option<Duration>,
    /// Of the card's work the shadows, those of the trees too.
    pub shadows: Option<Duration>,
    /// Of the card's work the trees, without their shadows.
    pub trees: Option<Duration>,
    /// Copying the picture out.
    pub copied: Duration,
}

/// A line on the ground, mixed into it by `share` of 256.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    /// Each at its height, in world units.
    pub ends: [(WorldPoint, f64); 2],
    pub colour: Rgb,
    pub share: u32,
}
