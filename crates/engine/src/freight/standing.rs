//! The ground that the buildings of a game stand on, as track and stations meet it
//! (`docs/evidence/track-laying-rules-v1.md`, *Buildings stop track*). The original keeps a
//! mark for each quarter of a terrain cell that a building's body covers (`+0x2139` of the
//! map), and asks it at both edges of each piece of track (`0x0049ed16`).

use std::collections::BTreeMap;
use std::f32::consts::FRAC_PI_2;
use std::sync::Arc;

use rt3_kit::quarters::{Quarters, QUARTERS};

use super::opening::{Body, Field, Standing, Stood};
use super::{Class, Freight, Loaded, OpeningDraws, Placed, CELL_UNITS};

/// By this version of the rule buildings that a game drew stand in the way of track.
pub const OBSTACLES_VERSION: u32 = 1;

/// Half the width of a piece of track, in world units (the corners of the maps' pieces).
pub const HALF_TRACK: f64 = crate::bridge::PIECE / 2.0;

/// What each kind of building covers, by its size.
#[derive(Debug, Clone)]
pub struct Bodies {
    /// The names of the kinds, by their index.
    names: Arc<[String]>,
    /// Whether each kind is a railway's: a station, what serves one or stands beside it.
    of_a_railway: Vec<bool>,
    /// How many buildings the map or the save brought.
    first: usize,
    /// Those a save brought, each as it stands turned; `None` for a station and what serves
    /// one, which stand on the track. Empty where their ground is known otherwise.
    saved: Vec<Option<Standing>>,
    /// Quarters across and down the map.
    side: [usize; 2],
    /// By the index of [`super::Settlement::models`].
    types: Vec<Type>,
    /// Those of each kind and size.
    of: BTreeMap<(usize, u32), Vec<usize>>,
    /// The buildings of the opening as the game drew them, by their place behind the first.
    opening: Vec<(Placed, Stood)>,
    /// The style of each town, by its id.
    styles: BTreeMap<u16, u32>,
}

/// A type of building.
#[derive(Debug, Clone)]
struct Type {
    /// As the installation names it, and the styles of town that have it.
    name: String,
    styles: u32,
    body: Arc<Body>,
    /// What is planted around it; empty for all but farms.
    crop: String,
}

/// How a building stands: its type, and its turn in radians.
struct Stands<'a> {
    of: &'a Type,
    turn: f32,
}

impl Loaded {
    /// What the buildings of a game on this map cover, whose opening was `drawn` so.
    pub fn bodies(&self, drawn: Option<OpeningDraws>) -> Bodies {
        let models = self.settlement.models.iter();
        let mut of: BTreeMap<(usize, u32), Vec<usize>> = BTreeMap::new();
        for (index, model) in models.clone().enumerate() {
            of.entry((model.kind, model.size)).or_default().push(index);
        }
        let types = models.zip(&self.plot.names).zip(&self.plot.bodies);
        let types = types.zip(&self.plot.crops);
        let types = types.map(|(((model, name), body), crop)| Type {
            name: name.clone(),
            styles: model.styles,
            body: Arc::clone(body),
            crop: crop.clone(),
        });
        let towns = self.settlement.towns.iter();
        let side = [self.land.cols, self.land.rows].map(|cells| cells * QUARTERS);
        let names = self.map.kinds.iter().map(|kind| kind.name.clone());
        Bodies {
            names: names.collect(),
            of_a_railway: (self.settlement.traits.iter())
                .map(|one| one.class == Class::Other)
                .collect(),
            first: self.map.buildings.len(),
            saved: Vec::new(),
            side,
            of,
            types: types.collect(),
            opening: self.drawn(drawn),
            styles: towns.map(|town| (town.id, town.style)).collect(),
        }
    }
}

impl Loaded {
    /// [`Loaded::bodies`] of a saved game: the buildings of the save are in the way too, by
    /// their own bodies and as they stand turned.
    pub fn saved_bodies(&self) -> Bodies {
        let bodies = self.bodies(None);
        let all = self.map.buildings.iter().zip(&self.plot.standing);
        let saved = all.map(|(placed, standing)| {
            let is_railway = bodies.is_of_a_railway(placed.kind);
            (!is_railway).then(|| standing.clone())
        });
        Bodies {
            saved: saved.collect(),
            ..bodies.clone()
        }
    }
}

/// The quarters that buildings cover now, and whose they are.
#[derive(Debug, Clone)]
pub struct Covered {
    marks: Quarters,
    /// By quarter: the building's place in the list and its kind.
    whose: BTreeMap<(i32, i32), (usize, usize)>,
    names: Arc<[String]>,
}

/// The ends of the ground of quarters, in world units: west, south, east, north.
fn bounds(quarters: impl Iterator<Item = (i32, i32)>) -> Option<[f64; 4]> {
    let ends = quarters.fold(None, |found: Option<[i32; 4]>, (x, z)| {
        let [a, b, c, d] = found.unwrap_or([x, z, x, z]);
        Some([a.min(x), b.min(z), c.max(x), d.max(z)])
    });
    let [west, south, east, north] = ends?;
    let line = |quarter: i32| f64::from(quarter) * CELL_UNITS / QUARTERS as f64;
    Some([west, south, east + 1, north + 1].map(line))
}

fn quarter(at: [f64; 2]) -> (i32, i32) {
    let [x, z] = at.map(|at| (at / CELL_UNITS * QUARTERS as f64).floor() as i32);
    (x, z)
}

impl Covered {
    /// No building at all.
    pub fn none(bodies: &Bodies) -> Covered {
        let [cols, rows] = bodies.side;
        Covered {
            marks: Quarters::none(cols, rows),
            whose: BTreeMap::new(),
            names: Arc::clone(&bodies.names),
        }
    }

    /// The building on whose ground a place of the world lies, by its place in the list,
    /// and what it is.
    pub fn at(&self, at: [f64; 2]) -> Option<(usize, &str)> {
        let (x, z) = quarter(at);
        if !self.marks.at(x, z) {
            return None;
        }
        let (building, kind) = *self.whose.get(&(x, z))?;
        Some((building, &self.names[kind]))
    }
}

impl Bodies {
    /// How a building stands that the game drew. One of the opening stands as it was drawn. Of
    /// one that came later only the place, the kind and the size are kept. Declared: its type
    /// is one of its kind and size that its town's style has, and its turn a quarter from none
    /// to three, both by its number.
    fn stands(&self, building: usize, placed: &Placed) -> Option<Stands<'_>> {
        if let Some(stood) = self.of_the_opening(building, placed) {
            return Some(Stands {
                of: &self.types[stood.model],
                turn: stood.turn,
            });
        }
        let all = self.of.get(&(placed.kind, placed.size))?;
        let style = self.styles.get(&placed.town).copied().unwrap_or(0).min(31);
        let own = all
            .iter()
            .filter(|one| self.types[**one].styles >> style & 1 == 1);
        let own: Vec<usize> = own.copied().collect();
        let own = if own.is_empty() { all } else { &own };
        Some(Stands {
            of: &self.types[own[building % own.len()]],
            turn: (building / own.len() % 4) as f32 * FRAC_PI_2,
        })
    }

    /// How the opening drew a building, if it did.
    fn of_the_opening(&self, building: usize, placed: &Placed) -> Option<&Stood> {
        let (one, stood) = self.opening.get(building.checked_sub(self.first)?)?;
        // Its place in the list may have gone to another since.
        (one == placed).then_some(stood)
    }

    /// What is sown around a farm of the opening: the crop, by the installation's name for
    /// it, and where. Of others it is not known.
    pub fn field(&self, building: usize, placed: &Placed) -> Option<(&str, Field)> {
        let stood = self.of_the_opening(building, placed)?;
        Some((&self.types[stood.model].crop, stood.field?))
    }

    /// The type a building is shown as, by the installation's name for it, its turn in
    /// radians and half its width and depth before it is turned, in world units.
    pub fn look(&self, building: usize, placed: &Placed) -> Option<(&str, f64, [f64; 2])> {
        let stands = self.stands(building, placed)?;
        let middle = [placed.x, placed.z];
        let [west, south, east, north] = bounds(stands.of.body.turned(middle, 0.0))?;
        let half = [east - west, north - south].map(|side| side / 2.0);
        Some((&stands.of.name, f64::from(stands.turn), half))
    }

    /// Every type [`Bodies::look`] can name for a building of these towns.
    pub fn all_looks(&self) -> impl Iterator<Item = &str> {
        let has = |styles: u32| {
            let mut towns = self.styles.values();
            towns.any(|style| *style > 31 || styles >> *style & 1 == 1)
        };
        let all = self.types.iter().filter(move |one| has(one.styles));
        all.map(|one| one.name.as_str())
    }

    /// Whether a kind is a railway's own: a station, what serves one or stands beside it.
    pub fn is_of_a_railway(&self, kind: usize) -> bool {
        self.of_a_railway.get(kind) == Some(&true)
    }

    /// Whether a game drew a building, by its number: it was not on the map or in the save.
    pub fn is_drawn(&self, building: usize) -> bool {
        building >= self.first
    }

    /// The corners of the ground a building covers, around it, in world units.
    pub fn outline(&self, building: usize, placed: &Placed) -> Option<Vec<[f64; 2]>> {
        let stands = self.stands(building, placed)?;
        let ground = stands.of.body.turned([placed.x, placed.z], stands.turn);
        let [west, south, east, north] = bounds(ground)?;
        Some(vec![
            [west, south],
            [east, south],
            [east, north],
            [west, north],
        ])
    }

    /// What the buildings cover that a game drew and that stand now, but for those that are
    /// `known` to be in the way otherwise.
    /// Those of a save are among them where it was asked for, as they stand.
    pub fn covered(&self, freight: &Freight, known: impl Fn(usize) -> bool) -> Covered {
        let mut all = Covered::none(self);
        for (index, placed) in freight.standing().filter(|(index, _)| !known(*index)) {
            let at = [placed.x, placed.z];
            let ground: Vec<(i32, i32)> = match self.saved.get(index) {
                Some(Some(saved)) => saved.body.turned(at, saved.turn).collect(),
                _ if index < self.first => continue,
                _ => match self.stands(index, placed) {
                    Some(one) => one.of.body.turned(at, one.turn).collect(),
                    None => continue,
                },
            };
            for (x, z) in ground {
                all.marks.set(x, z);
                all.whose.entry((x, z)).or_insert((index, placed.kind));
            }
        }
        all
    }
}
