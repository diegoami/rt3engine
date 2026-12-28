//! Builds up the towns and regions of a new game.
//!
//! A shipped map stands almost empty: it lists what each town and region may
//! have and how much of it, and a new game draws the buildings
//! (`0x004235c0`), three years before it opens. This module follows the
//! original's numbers and draws. Where a building fits is simpler here
//! (`docs/evidence/freight-model-v1.md`, *Declared*).

use super::draws::{Draws, OpeningDraws, Original};
use super::{BuildingKind, Ground, Land, Placed, CELL_SIDE};
use crate::rng::SplitMix64;

/// What a town builds of, in the original's order: industries, then
/// municipal buildings, then houses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    House,
    Industry,
    Municipal,
    Other,
}

/// What settling needs to know of a kind beside its recipes, by the same
/// index as [`super::FreightMap::kinds`].
#[derive(Debug, Clone, PartialEq)]
pub struct Trait {
    pub class: Class,
    /// Stands in the water at a shore.
    pub at_shore: bool,
    /// The first year it is built.
    pub first_year: i32,
    /// The scenario has it.
    pub allowed: bool,
    /// The most a town holds (`0x004128e0`).
    pub most: usize,
    /// How likely a town of each of five sizes adds it, for a municipal one.
    pub weights: [i32; 5],
}

/// One look of a kind: a `.bty` type.
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    pub kind: usize,
    pub size: u32,
    /// A bit for each town style that has it.
    pub styles: u32,
    /// Stands on a ring outside its town, as the farms with crops do.
    pub outside: bool,
}

/// A town, or a region of open land.
#[derive(Debug, Clone, PartialEq)]
pub struct Town {
    pub id: u16,
    pub name: String,
    pub region: bool,
    /// The marker in terrain cells; a region's means nothing.
    pub x: f64,
    pub z: f64,
    pub reach: f64,
    pub size: f64,
    pub style: u32,
    /// Industries it may have, with their chances.
    pub industries: Vec<(usize, f64)>,
}

/// The towns of a map and the rules they build by.
#[derive(Debug, Clone, PartialEq)]
pub struct Settlement {
    pub towns: Vec<Town>,
    /// The town or region of each coarse cell.
    pub owners: Vec<u16>,
    pub traits: Vec<Trait>,
    pub models: Vec<Model>,
    /// 0 to 4, from depression to boom.
    pub economy: usize,
    /// The scenario's own factor on every number.
    pub density: f64,
    /// The year the buildings go up.
    pub year: i32,
    /// The map is one of the campaign, whose towns vary less.
    pub campaign: bool,
}

/// Town sizes that part the five ranges (`0x005f3a40`).
const RANGES: [f64; 4] = [62.5, 87.5, 117.5, 155.0];
/// Sizes a building should have in a town of each range, houses second
/// (`0x005ee1e0`).
pub(super) const FITTING: [[f64; 2]; 5] =
    [[1.0, 1.0], [1.5, 1.5], [2.0, 2.2], [2.5, 2.7], [3.0, 3.1]];
/// Percent a town's size may start above or below the map's (`0x00438080`).
const SIZE_SPREAD: f64 = 22.0;
/// The same on a map of the campaign (`0x00438161`), and the least of all.
const CAMPAIGN_SPREAD: f64 = 9.9f32 as f64;
const LEAST_SPREAD: f64 = 3.0;
/// How near a building may stand to another, in terrain cells (declared; the
/// nearest pairs in two original games are 0.5 apart).
const SPACING: f64 = 0.5;
/// How far from land a port may stand, in terrain cells (declared; so do the
/// eight in two original games).
const PORT_REACH: i32 = 3;

pub(super) fn range(size: f64) -> usize {
    let size = size.trunc();
    RANGES.iter().filter(|bound| size >= **bound).count()
}

/// The buildings a town or a region of `cells` coarse cells of land should
/// have, each counted by its size (`0x004234e0`).
pub(super) fn target(
    town: &Town,
    size: f64,
    cells: usize,
    class: Class,
    state: usize,
    density: f64,
) -> f64 {
    let part = size / 100.0 * density;
    let range = range(size);
    if town.region {
        let share = match class {
            Class::House => 0.5,
            Class::Industry => 1.0,
            _ => 0.0,
        };
        part * share * [0.94, 0.97, 1.0, 1.03, 1.06][state] * cells as f64 * 0.02
    } else {
        let share = match class {
            Class::House => 4.0 * [1.15, 1.08, 1.0, 1.0, 1.0][range],
            Class::Industry => [0.85, 0.85, 0.92, 0.87, 0.8][range],
            Class::Municipal => 0.9 * [0.7, 0.85, 1.0, 1.15, 1.3][range],
            Class::Other => 0.0,
        };
        part * share * [0.9, 0.95, 1.0, 1.05, 1.1][state] * 5.0
    }
}

/// Whether a building of a kind may stand at a place, for what the model does not know of.
type Clear<'a> = &'a dyn Fn(usize, [f64; 2]) -> bool;

pub(super) struct Builder<'a, D = SplitMix64> {
    pub land: &'a Land,
    pub ground: &'a Ground,
    pub rules: &'a Settlement,
    pub rng: D,
    pub placed: Vec<Placed>,
    /// The year it builds in.
    pub year: i32,
    /// How many looks are tried for one building, and places for one at a shore.
    pub looks: usize,
    pub shore_tries: i32,
    /// `None` where nothing else is on the map.
    pub clear: Option<Clear<'a>>,
}

/// Draws the buildings of a new game by the engine's own rules and returns `standing` with
/// them added. The same seed gives the same towns. Games that draw as the original does
/// have [`super::opening`].
pub fn settle(
    land: &Land,
    ground: &Ground,
    kinds: &[BuildingKind],
    rules: &Settlement,
    standing: Vec<Placed>,
    seed: u64,
) -> Vec<Placed> {
    debug_assert_eq!(kinds.len(), rules.traits.len());
    let mut builder = Builder {
        land,
        ground,
        rules,
        rng: SplitMix64::new(seed),
        placed: standing,
        year: rules.year,
        looks: 15,
        shore_tries: 700,
        clear: None,
    };
    let sizes = builder.sizes();
    for (town, size) in rules.towns.iter().zip(sizes) {
        builder.build_up(town, size);
    }
    builder.placed
}

/// The sizes the towns of a new game have, by their places: those its
/// buildings are drawn by.
pub fn sizes(
    land: &Land,
    ground: &Ground,
    rules: &Settlement,
    seed: u64,
    drawn: Option<OpeningDraws>,
) -> Vec<f64> {
    if let Some(drawn) = drawn {
        let state = drawn.number;
        return original_sizes(rules, drawn.version, &mut Original { state });
    }
    let mut builder = Builder {
        land,
        ground,
        rules,
        rng: SplitMix64::new(seed),
        placed: Vec::new(),
        year: rules.year,
        looks: 0,
        shore_tries: 0,
        clear: None,
    };
    builder.sizes()
}

/// The sizes the original draws for the towns of a new game, one draw for each town that
/// is no region, in the order of their list (`0x00438127`).
pub(super) fn original_sizes(
    rules: &Settlement,
    version: u32,
    original: &mut Original,
) -> Vec<f64> {
    let whole = match version >= 2 && rules.campaign {
        true => CAMPAIGN_SPREAD,
        false => SIZE_SPREAD,
    };
    let size = |town: &Town| {
        if town.region {
            return town.size;
        }
        let spread = spread(whole, town.size);
        let percent = f64::from(100 + original.between(-spread, spread));
        // It is kept in single precision.
        f64::from((percent / 100.0 * town.size) as f32)
    };
    rules.towns.iter().map(size).collect()
}

/// Percent a town of a size may start above or below it: large towns vary less and small
/// ones more.
fn spread(whole: f64, size: f64) -> i32 {
    let part = match size {
        s if s > 450.0 => 0.15,
        s if s > 400.0 => 0.35,
        s if s > 300.0 => 0.65,
        s if s > 200.0 => 0.8,
        s if s < 50.0 => 1.3,
        _ => 1.0,
    };
    f64::from((whole * part) as f32).max(LEAST_SPREAD) as i32
}

impl<D: Draws> Builder<'_, D> {
    /// Draws a kind the town may still have, or gives up after 250 draws.
    pub(super) fn choose(&mut self, town: &Town, size: f64, class: Class) -> Option<usize> {
        let (rules, year) = (self.rules, self.year);
        let able = |kind: usize| {
            let traits = &rules.traits[kind];
            traits.class == class && traits.allowed && traits.first_year <= year
        };
        let candidates = town
            .industries
            .iter()
            .filter(|(kind, _)| able(*kind))
            .count();
        if class == Class::Industry && candidates == 0 {
            return None;
        }
        // Draws before a second one of a kind is taken.
        let patience = match class {
            Class::Industry => 50,
            Class::Municipal => 4,
            _ => 0,
        };
        for tries in 1..=250 {
            let kind = match class {
                Class::Industry => {
                    let last = town.industries.len() as i32 - 1;
                    let (kind, chance) = town.industries[self.rng.between(0, last) as usize];
                    if candidates > 1 && chance < f64::from(self.rng.between(0, 1000)) / 1000.0 {
                        continue;
                    }
                    kind
                }
                Class::Municipal => self.municipal(range(size))?,
                _ => rules.traits.iter().position(|t| t.class == Class::House)?,
            };
            if !able(kind) {
                continue;
            }
            if town.region || class == Class::House {
                return Some(kind);
            }
            let alike = self
                .placed
                .iter()
                .filter(|b| b.town == town.id && b.kind == kind)
                .count();
            if (tries >= patience || alike == 0) && alike < rules.traits[kind].most {
                return Some(kind);
            }
        }
        None
    }

    /// `0x00412ca0`.
    fn municipal(&mut self, range: usize) -> Option<usize> {
        let weight = |t: &Trait| match t.class {
            Class::Municipal => t.weights[range].max(0),
            _ => 0,
        };
        let total: i32 = self.rules.traits.iter().map(weight).sum();
        if total == 0 {
            return None;
        }
        let mut draw = self.rng.between(0, total - 1);
        self.rules.traits.iter().position(|t| {
            draw -= weight(t);
            draw < 0
        })
    }
}

impl Builder<'_> {
    /// Towns vary first, all of them, and then build.
    fn sizes(&mut self) -> Vec<f64> {
        let towns = self.rules.towns.iter();
        towns
            .map(|town| match town.region {
                true => town.size,
                false => self.varied(town.size),
            })
            .collect()
    }

    fn varied(&mut self, size: f64) -> f64 {
        let spread = spread(SIZE_SPREAD, size);
        size * f64::from(100 + self.rng.between(-spread, spread)) / 100.0
    }

    fn build_up(&mut self, town: &Town, size: f64) {
        let cells: Vec<usize> = (0..self.ground.cells())
            .filter(|&cell| self.rules.owners.get(cell) == Some(&town.id))
            .filter(|&cell| is_open(self.land, self.ground, cell))
            .collect();
        if cells.is_empty() {
            return;
        }
        for class in [Class::Industry, Class::Municipal, Class::House] {
            let standing: u32 = self
                .placed
                .iter()
                .filter(|b| b.town == town.id && self.rules.traits[b.kind].class == class)
                .map(|b| b.size)
                .sum();
            let wanted = target(
                town,
                size,
                cells.len(),
                class,
                self.rules.economy,
                self.rules.density,
            );
            let mut left = (wanted - f64::from(standing)).max(0.0) as i64;
            while left > 0 {
                let Some(kind) = self.choose(town, size, class) else {
                    break;
                };
                let built = self.place(town, size, kind, class == Class::House, &cells);
                left -= i64::from(built).max(1);
            }
        }
    }

    /// Puts one of the kind's models down and returns its size, or 0 when no
    /// place was found (`0x00422ee0`).
    pub(super) fn place(
        &mut self,
        town: &Town,
        size: f64,
        kind: usize,
        house: bool,
        cells: &[usize],
    ) -> u32 {
        let rules = self.rules;
        let models: Vec<&Model> = rules
            .models
            .iter()
            .filter(|m| m.kind == kind && m.styles >> town.style.min(31) & 1 == 1)
            .collect();
        if models.is_empty() {
            return 0;
        }
        let fitting = FITTING[range(size)][usize::from(house)];
        let at_shore = rules.traits[kind].at_shore;
        for _ in 0..self.looks {
            let model = self.fit(&models, fitting, town.region, house);
            for attempt in 1..=if at_shore { self.shore_tries } else { 35 } {
                let (x, z) = self.spot(town, model, attempt, cells);
                let clear = |at| self.clear.is_none_or(|clear| clear(kind, at));
                if self.stands(town, x, z, at_shore) && clear([x, z]) {
                    self.placed.push(Placed {
                        kind,
                        x,
                        z,
                        size: model.size,
                        town: town.id,
                    });
                    return model.size;
                }
            }
        }
        0
    }

    /// Draws a model whose size suits the place.
    fn fit<'m>(
        &mut self,
        models: &[&'m Model],
        fitting: f64,
        region: bool,
        house: bool,
    ) -> &'m Model {
        let mut tries = 0;
        loop {
            tries += 1;
            let model = models[self.rng.between(0, models.len() as i32 - 1) as usize];
            let off = (f64::from(model.size) - fitting).abs();
            let suits = if region && tries < 10 {
                model.size == 1
            } else if house {
                off < 1.5 || f64::from(self.rng.between(0, 100)) < (3.0 - off) / off * 100.0
            } else {
                let least = if tries > 20 { 20 } else { i32::MIN };
                self.rng.between(0, 100) < ((100.0 - off * 50.0) as i32).max(least)
            };
            if suits || tries >= 30 {
                return model;
            }
        }
    }

    /// Draws a point: anywhere in a region, close to a town's marker at first
    /// and wider with each attempt, or on the ring outside it.
    fn spot(&mut self, town: &Town, model: &Model, attempt: i32, cells: &[usize]) -> (f64, f64) {
        if town.region {
            let cell = cells[self.rng.between(0, cells.len() as i32 - 1) as usize];
            let inside = |rng: &mut SplitMix64| f64::from(rng.between(0, 39)) / 10.0;
            let side = CELL_SIDE as f64;
            return (
                (cell % self.ground.cols) as f64 * side + inside(&mut self.rng),
                (cell / self.ground.cols) as f64 * side + inside(&mut self.rng),
            );
        }
        if model.outside {
            let (near, far) = ((town.reach * 4.0) as i32, (town.reach * 9.5) as i32);
            let away = f64::from(self.rng.between(near, far)) / 10.0;
            let (x, z) = self.direction();
            return (town.x + away * x, town.z + away * z);
        }
        let reach = town.reach * f64::from((attempt + 2).min(22)) / 22.0;
        let most = (reach * 10.0) as i32;
        let x = f64::from(self.rng.between(-most, most)) / 10.0;
        let z = f64::from(self.rng.between(-most, most)) / 10.0;
        (town.x + x, town.z + z)
    }

    /// A direction drawn evenly. The original takes the sine and cosine of an
    /// angle, which platforms round differently; a point in a disc needs only
    /// a square root, which IEEE 754 fixes.
    fn direction(&mut self) -> (f64, f64) {
        loop {
            let x = f64::from(self.rng.between(-1000, 1000));
            let z = f64::from(self.rng.between(-1000, 1000));
            let square = x * x + z * z;
            if square > 0.0 && square <= 1_000_000.0 {
                let length = square.sqrt();
                return (x / length, z / length);
            }
        }
    }

    fn class_at(&self, x: f64, z: f64) -> Option<u8> {
        class_at(self.land, x, z)
    }

    /// Whether a building may stand here: in its own place, on dry land or, for
    /// a port, on water by the land, and clear of the others.
    fn stands(&self, town: &Town, x: f64, z: f64, at_shore: bool) -> bool {
        let (Some(cell), Some(class)) = (self.ground.cell_at(x, z), self.class_at(x, z)) else {
            return false;
        };
        if self.rules.owners.get(cell) != Some(&town.id) || (class != 0) != at_shore {
            return false;
        }
        let by_land = || {
            (-PORT_REACH..=PORT_REACH).any(|dz| {
                (-PORT_REACH..=PORT_REACH)
                    .any(|dx| self.class_at(x + f64::from(dx), z + f64::from(dz)) == Some(0))
            })
        };
        (!at_shore || by_land())
            && self
                .placed
                .iter()
                .all(|b| (b.x - x) * (b.x - x) + (b.z - z) * (b.z - z) >= SPACING * SPACING)
    }
}

fn class_at(land: &Land, x: f64, z: f64) -> Option<u8> {
    if !(x >= 0.0 && z >= 0.0) {
        return None;
    }
    let (col, row) = (x as usize, z as usize);
    (col < land.cols && row < land.rows).then(|| land.classes[row * land.cols + col])
}

/// Whether the middle of a cell is land, which is what a region's size is
/// counted by (`0x00421730`).
pub(super) fn is_open(land: &Land, ground: &Ground, cell: usize) -> bool {
    let (x, z) = ground.centre(cell);
    !matches!(class_at(land, x, z), Some(1 | 4) | None)
}
