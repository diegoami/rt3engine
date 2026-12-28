//! From which side a place is seen that stands in a wood (#653): the view on the graphics card
//! looks at it from low down, and a tree or a hill before it would hide it from one who
//! watches. The trees stay as they are; the view turns.

use engine::track::WorldPoint;

use super::SessionHost;
use crate::on_card::Tree;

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
/// So much may be hidden without the view turning for it.
const LITTLE: f64 = 0.15;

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

impl SessionHost {
    /// How the view is turned and raised beyond its own steps, in degrees.
    pub fn lean(&self) -> [f64; 2] {
        self.lean
    }

    pub fn set_lean(&mut self, lean: [f64; 2]) {
        self.lean = lean;
    }

    fn height_at(&self, at: WorldPoint) -> f64 {
        let terrain = self.terrain.as_ref();
        let height = terrain.and_then(|terrain| raster3d::ground_at(terrain, at[0], at[1]));
        height.unwrap_or(0.0)
    }

    /// How the view leans to see a place from a zoom with the least before it: not at all
    /// where it is seen well enough, and never without a card, whose picture alone is from low
    /// down.
    pub fn clear_lean(&self, at: WorldPoint, zoom: f64) -> [f64; 2] {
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
                    lost += usize::from(tree || hill());
                }
            }
            lost as f64 / (ACROSS.len() * UP.len()) as f64
        };
        let mut best = ([0.0; 2], hidden([0.0; 2]));
        if best.1 <= LITTLE {
            return best.0;
        }
        let steps = (180.0 / TURN) as i32;
        for turn in (1 - steps)..=steps {
            for raise in RAISES {
                let lean = [f64::from(turn) * TURN, raise];
                let costs = lean[0].abs() / 180.0 * TURN_COSTS
                    + raise / RAISES[RAISES.len() - 1] * RAISE_COSTS;
                if costs < best.1 {
                    let all = hidden(lean) + costs;
                    if all < best.1 {
                        best = (lean, all);
                    }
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
