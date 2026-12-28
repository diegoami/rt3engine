//! The ground that the buildings of a game stand on, as track and stations meet it
//! (`docs/evidence/track-laying-rules-v1.md`, *Buildings stop track*). The original keeps a
//! mark for each quarter of a terrain cell that a building's body covers (`+0x2139` of the
//! map), and asks it at both edges of each piece of track (`0x0049ed16`).

use std::collections::BTreeMap;
use std::sync::Arc;

use rt3_kit::quarters::{Quarters, QUARTERS};

use super::opening::{Body, Standing};
use super::{Class, Freight, Loaded, Placed, CELL_UNITS};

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
    of: BTreeMap<(usize, u32), Arc<Body>>,
    /// The types of each kind and size as the installation names them, with the styles of
    /// town that have them.
    looks: BTreeMap<(usize, u32), Vec<(u32, String)>>,
    /// The style of each town, by its id.
    styles: BTreeMap<u16, u32>,
}

impl Loaded {
    /// What the buildings of a game on this map cover: of the types of a kind and a size the
    /// first, for which of them a building was drawn as is not kept.
    pub fn bodies(&self) -> Bodies {
        let mut of = BTreeMap::new();
        let mut looks: BTreeMap<(usize, u32), Vec<(u32, String)>> = BTreeMap::new();
        for (model, name) in self.settlement.models.iter().zip(&self.plot.names) {
            let same = looks.entry((model.kind, model.size)).or_default();
            same.push((model.styles, name.clone()));
        }
        let towns = self.settlement.towns.iter();
        for (model, body) in self.settlement.models.iter().zip(&self.plot.bodies) {
            let same = of.entry((model.kind, model.size));
            same.or_insert_with(|| Arc::clone(body));
        }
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
            looks,
            styles: towns.map(|town| (town.id, town.style)).collect(),
        }
    }
}

impl Loaded {
    /// [`Loaded::bodies`] of a saved game: the buildings of the save are in the way too, by
    /// their own bodies and as they stand turned.
    pub fn saved_bodies(&self) -> Bodies {
        let bodies = self.bodies();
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
    /// The type a building is shown as, by the installation's name for it: one of its kind and
    /// size that its town's style has. Declared: which of them goes by its number, for what
    /// the game drew is not kept.
    pub fn look(&self, building: usize, placed: &Placed) -> Option<&str> {
        let all = self.looks.get(&(placed.kind, placed.size))?;
        let style = self.styles.get(&placed.town).copied().unwrap_or(0).min(31);
        let own: Vec<&String> = (all.iter())
            .filter(|(styles, _)| styles >> style & 1 == 1)
            .map(|(_, name)| name)
            .collect();
        match own.is_empty() {
            true => all.get(building % all.len()).map(|(_, name)| name.as_str()),
            false => Some(own[building % own.len()].as_str()),
        }
    }

    /// Every type [`Bodies::look`] can name for a building of these towns.
    pub fn all_looks(&self) -> impl Iterator<Item = &str> {
        let has = |styles: u32| {
            let mut towns = self.styles.values();
            towns.any(|style| styles >> (*style).min(31) & 1 == 1)
        };
        let all = self.looks.values().flatten();
        all.filter(move |(styles, _)| has(*styles))
            .map(|(_, name)| name.as_str())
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
    pub fn outline(&self, placed: &Placed) -> Option<Vec<[f64; 2]>> {
        let body = self.of.get(&(placed.kind, placed.size))?;
        let all = body.unturned([placed.x, placed.z]);
        let bounds = all.fold(None, |found: Option<[i32; 4]>, (x, z)| {
            let [a, b, c, d] = found.unwrap_or([x, z, x, z]);
            Some([a.min(x), b.min(z), c.max(x), d.max(z)])
        });
        let [west, south, east, north] = bounds?;
        let line = |quarter: i32| f64::from(quarter) * CELL_UNITS / QUARTERS as f64;
        let (west, south, east, north) = (line(west), line(south), line(east + 1), line(north + 1));
        Some(vec![
            [west, south],
            [east, south],
            [east, north],
            [west, north],
        ])
    }

    /// What the buildings cover that a game drew and that stand now, but for those that are
    /// `known` to be in the way otherwise. Declared: each stands unturned, as it is drawn.
    /// Those of a save are among them where it was asked for, as they stand.
    pub fn covered(&self, freight: &Freight, known: impl Fn(usize) -> bool) -> Covered {
        let mut all = Covered::none(self);
        for (index, placed) in freight.standing().filter(|(index, _)| !known(*index)) {
            let at = [placed.x, placed.z];
            let ground: Vec<(i32, i32)> = match self.saved.get(index) {
                Some(Some(saved)) => saved.body.turned(at, f64::from(saved.turn)).collect(),
                _ if index < self.first => continue,
                _ => match self.of.get(&(placed.kind, placed.size)) {
                    Some(body) => body.unturned(at).collect(),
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
