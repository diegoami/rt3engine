//! From which side a place is seen that stands in a wood or behind a house (#653): the view on
//! the graphics card looks at it from low down, and a tree, a building or a hill before it
//! would hide it from one who watches. They stay as they are; the view turns.

use std::cell::Ref;

use client_core::scene::{ModelInput, FIXED_PER_UNIT};
use engine::track::{distance, WorldPoint};

use super::SessionHost;
use crate::on_card::Tree;
use crate::world::{Round, Sight};

/// The points looked at, about a building's middle: to its sides, and up.
const ACROSS: [f64; 5] = [-45.0, -22.0, 0.0, 22.0, 45.0];
const UP: [f64; 2] = [8.0, 26.0];
/// How many steps of a way are tried against the ground.
const STEPS: usize = 8;
/// The turns and the steeper looks that are tried, in degrees.
const TURN: f64 = 22.5;
const RAISES: [f64; 4] = [0.0, 12.0, 24.0, 36.0];
/// What half a turn is worth, and the steepest look, in parts of what is hidden.
const TURN_COSTS: f64 = 0.35;
const RAISE_COSTS: f64 = 0.35;
/// So much may be hidden without the view turning for it, and so much less has to be beside a
/// train.
const LITTLE: f64 = 0.15;
const MUCH: f64 = 0.2;

/// Whether a tree stands in the way from the eye to a point. Its foot lets most of the
/// light through, and so does the edge of its crown.
fn hides((foot, wide, high): &Tree, floor: f64, eye: [f64; 3], to: [f64; 3]) -> bool {
    let way = [to[0] - eye[0], to[2] - eye[2]];
    let long = way[0] * way[0] + way[1] * way[1];
    let from = [foot[0] - eye[0], foot[1] - eye[2]];
    let part = (from[0] * way[0] + from[1] * way[1]) / long.max(1e-9);
    if !(0.0..0.97).contains(&part) {
        return false;
    }
    let aside = [from[0] - way[0] * part, from[1] - way[1] * part];
    let over = eye[1] + (to[1] - eye[1]) * part - floor;
    aside[0].hypot(aside[1]) < 0.75 * wide && (0.25 * high..0.95 * high).contains(&over)
}

/// A building as the box of its model, but for the uppermost, where a chimney stands alone.
struct Solid {
    at: WorldPoint,
    base: f64,
    /// Its axis across; the one along is a quarter turn after it.
    across: WorldPoint,
    low: [f64; 3],
    high: [f64; 3],
}

/// The buildings of a country as they were last laid out, and the middle of it.
pub(super) struct Solids {
    about: WorldPoint,
    all: Vec<Solid>,
}

/// How far such a country goes, in world units.
const COUNTRY: f64 = 3_000.0;
/// How much of a model's height counts.
const BODY: f64 = 0.75;

impl Solid {
    fn of(one: &ModelInput) -> Option<Solid> {
        let [low, high] = one.model.bounds()?;
        let units = |corner: [i64; 3]| corner.map(|value| value as f64 / FIXED_PER_UNIT as f64);
        let (low, mut high) = (units(low), units(high));
        high[2] *= BODY;
        Some(Solid {
            at: one.at,
            base: one.base,
            across: [one.along[1], -one.along[0]],
            low,
            high,
        })
    }

    /// A point as its model has it.
    fn local(&self, [x, y, z]: [f64; 3]) -> [f64; 3] {
        let (east, north) = (x - self.at[0], z - self.at[1]);
        [
            east * self.across[0] + north * self.across[1],
            north * self.across[0] - east * self.across[1],
            y - self.base,
        ]
    }

    /// Whether a place is in it, or at its wall.
    fn holds(&self, at: WorldPoint) -> bool {
        let local = self.local([at[0], self.base, at[1]]);
        (0..2).all(|axis| (self.low[axis] - 6.0..self.high[axis] + 6.0).contains(&local[axis]))
    }

    /// Whether it stands in the way from the eye to a point.
    fn hides(&self, eye: [f64; 3], to: [f64; 3]) -> bool {
        let (from, to) = (self.local(eye), self.local(to));
        let (mut first, mut last) = (0.0_f64, 0.97_f64);
        for axis in 0..3 {
            let way = to[axis] - from[axis];
            let ends = [self.low[axis], self.high[axis]].map(|end| (end - from[axis]) / way);
            if way.abs() < 1e-9 {
                if !(self.low[axis]..self.high[axis]).contains(&from[axis]) {
                    return false;
                }
                continue;
            }
            first = first.max(ends[0].min(ends[1]));
            last = last.min(ends[0].max(ends[1]));
        }
        first < last
    }
}

impl SessionHost {
    /// How the view is turned and raised beyond its own steps, in degrees.
    pub fn lean(&self) -> [f64; 2] {
        self.lean
    }

    pub fn set_lean(&mut self, lean: [f64; 2]) {
        self.stop_moving();
        self.lean = lean;
    }

    fn height_at(&self, at: WorldPoint) -> f64 {
        let terrain = self.terrain.as_ref();
        let height = terrain.and_then(|terrain| raster3d::ground_at(terrain, at[0], at[1]));
        height.unwrap_or(0.0)
    }

    /// The buildings and the houses of the towns so near to a place, but for the one that it
    /// is itself. To lay them out takes some time: they are kept for the country about, and
    /// laid out anew for the start of a flight alone, or where the view has left it.
    fn solids_near(&self, at: WorldPoint, reach: f64, anew: bool) -> Ref<'_, [Solid]> {
        let holds = |kept: &Solids| distance(kept.about, at) + reach <= COUNTRY;
        if anew || !self.solids.borrow().as_ref().is_some_and(holds) {
            let sight = Sight::round(Round {
                middle: at,
                within: 0.0,
                nearest: 1.0,
                focal: COUNTRY,
            });
            let all = self.buildings(&self.still_input(), Some(&sight));
            let near = |one: &&ModelInput| distance(one.at, at) < COUNTRY;
            let all = all.iter().flatten().filter(near).filter_map(Solid::of);
            let all = all.collect();
            *self.solids.borrow_mut() = Some(Solids { about: at, all });
        }
        Ref::map(self.solids.borrow(), |kept| {
            kept.as_ref().map_or(&[][..], |kept| &kept.all)
        })
    }

    /// How the view leans to see a place from a zoom with the least before it: not at all
    /// where it is seen well enough, and never without a card, whose picture alone is from low
    /// down. The view flies there, and nobody sees what it passes.
    pub fn clear_lean(&self, at: WorldPoint, zoom: f64) -> [f64; 2] {
        self.least_hidden(at, zoom, [0.0; 2], false)
    }

    /// The same beside a train, for a view that leans `now` and turns before everybody's eyes:
    /// a little way, for much, and through nothing that hides more.
    pub(crate) fn clear_lean_on(&self, at: WorldPoint, zoom: f64, now: [f64; 2]) -> [f64; 2] {
        self.least_hidden(at, zoom, now, true)
    }

    fn least_hidden(&self, at: WorldPoint, zoom: f64, now: [f64; 2], rides: bool) -> [f64; 2] {
        let Some(grove) = self.assets.as_ref().and_then(|all| all.grove.as_ref()) else {
            return [0.0; 2];
        };
        if !self.in_perspective() {
            return [0.0; 2];
        }
        let by = zoom.exp2() / f64::from(self.view().px_per_cell());
        let centre = self.view().centre();
        // Where the eye is from a place, and which way right is, for a lean.
        let sight = |lean| {
            let camera = raster3d::Camera3::of(self.view(), self.width, self.height).ok()?;
            let sighted = camera.leaning(lean).with_lens(by, None).sighted()?;
            let eye = sighted.eye;
            let from = [eye[0] - centre[0], eye[1], eye[2] - centre[1]];
            Some((from, sighted.right))
        };
        let ground = self.height_at(at);
        let reach = sight([0.0; 2]).map_or(0.0, |(from, _)| from[0].hypot(from[2]));
        let trees: Vec<(Tree, f64)> = (self.card.trees_near(grove, at, reach + 60.0))
            .into_iter()
            .map(|tree| (tree, self.height_at(tree.0)))
            .collect();
        let far = reach + 100.0;
        let solids = self.solids_near(at, far, !rides);
        let solids: Vec<&Solid> = (solids.iter())
            .filter(|one| distance(one.at, at) < far && !one.holds(at))
            .collect();
        let hidden = |lean| {
            let Some((from, right)) = sight(lean) else {
                return 1.0;
            };
            let eye = [at[0] + from[0], ground + from[1], at[1] + from[2]];
            let mut lost = 0;
            for aside in ACROSS {
                for up in UP {
                    let to = [
                        at[0] + right[0] * aside,
                        ground + up,
                        at[1] + right[2] * aside,
                    ];
                    let on =
                        |part: f64| [0, 1, 2].map(|axis| eye[axis] + (to[axis] - eye[axis]) * part);
                    let hill = || {
                        (0..STEPS).any(|step| {
                            let [x, y, z] = on(step as f64 / STEPS as f64);
                            self.height_at([x, z]) > y
                        })
                    };
                    let tree = trees
                        .iter()
                        .any(|(tree, floor)| hides(tree, *floor, eye, to));
                    let house = || solids.iter().any(|one| one.hides(eye, to));
                    lost += usize::from(tree || house() || hill());
                }
            }
            lost as f64 / (ACROSS.len() * UP.len()) as f64
        };
        let first = hidden(now);
        if first <= LITTLE {
            return now;
        }
        let mut best = (now, if rides { first - MUCH } else { first });
        let steps = if rides { 2 } else { (180.0 / TURN) as i32 };
        for turn in -steps..=steps {
            let turn = f64::from(turn) * TURN;
            for raise in RAISES {
                let rises = raise - now[1];
                if rides && rises.abs() > RAISES[1] {
                    continue;
                }
                let costs = turn.abs() / 180.0 * TURN_COSTS
                    + raise / RAISES[RAISES.len() - 1] * RAISE_COSTS;
                if costs >= best.1 {
                    continue;
                }
                let part = |part: f64| [now[0] + turn * part, now[1] + rises * part];
                let all = hidden(part(1.0)) + costs;
                let passes = || [0.33, 0.67].iter().all(|on| hidden(part(*on)) <= first);
                if all < best.1 && (!rides || passes()) {
                    best = (part(1.0), all);
                }
            }
        }
        best.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_house_hides_what_is_behind_it_and_not_what_is_over_or_beside_it() {
        // Sixty wide, twenty deep and thirty high, a quarter turned at first.
        let house = |across| Solid {
            at: [100.0, 0.0],
            base: 5.0,
            across,
            low: [-30.0, -10.0, 0.0],
            high: [30.0, 10.0, 30.0],
        };
        let (wide, narrow) = (house([0.0, 1.0]), house([1.0, 0.0]));
        let eye = [0.0, 20.0, 0.0];
        assert!(wide.hides(eye, [200.0, 20.0, 0.0]));
        assert!(wide.hides(eye, [200.0, 20.0, 40.0]));
        assert!(!narrow.hides(eye, [200.0, 20.0, 40.0]), "beside it");
        assert!(!wide.hides(eye, [80.0, 20.0, 0.0]), "before it");
        assert!(!wide.hides([0.0, 60.0, 0.0], [200.0, 30.0, 0.0]), "over it");
        assert!(wide.holds([100.0, 25.0]) && !narrow.holds([100.0, 25.0]));
    }

    #[test]
    fn a_tree_hides_what_is_behind_its_crown_alone() {
        let tree: Tree = ([100.0, 0.0], 20.0, 40.0);
        let eye = [0.0, 25.0, 0.0];
        assert!(hides(&tree, 0.0, eye, [200.0, 15.0, 0.0]));
        assert!(!hides(&tree, 0.0, eye, [90.0, 15.0, 0.0]), "it is behind");
        assert!(!hides(&tree, 0.0, eye, [200.0, 15.0, 60.0]), "aside");
        assert!(
            !hides(&tree, 0.0, [0.0, 90.0, 0.0], [200.0, 15.0, 0.0]),
            "over it"
        );
        assert!(
            !hides(&tree, 30.0, [0.0, 34.0, 0.0], [200.0, 34.0, 0.0]),
            "under it"
        );
    }
}
