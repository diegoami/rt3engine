//! The ground under buildings, made flat as the original makes it
//! (`docs/evidence/gpu3d-v1.md`, *The ground under buildings*). For the picture alone: the
//! game's own ground, by which trains climb and track is priced, stays as the map has it.

use std::collections::{BTreeSet, HashMap, HashSet};

use client_core::scene::{local_x_axis, TerrainLayer, CELL_UNITS};
use client_core::WorldPoint;
use rt3_kit::typed::BuildingType;

/// Quarters of a cell, by which the original keeps what ground a building takes.
const QUARTERS: i64 = 4;
/// Samples of a type's grid to a sixteenth of a cell, and sixteenths to a cell.
const SAMPLES: usize = 3;
const SIXTEENTHS: f64 = 16.0;

/// The ground each type of building takes, by its names in small letters: places from its
/// middle, in cells, across it and down its grid.
#[derive(Debug, Clone, Default)]
pub struct Bodies(HashMap<String, Vec<[f32; 2]>>);

impl Bodies {
    pub fn new<'a>(types: impl Iterator<Item = &'a BuildingType>) -> Bodies {
        let mut all = HashMap::new();
        for one in types {
            let Some(grid) = &one.grid else { continue };
            let (rows, cols) = (grid.rows() / SAMPLES, grid.cols() / SAMPLES);
            let taken = |row: usize, col: usize| {
                (0..SAMPLES * SAMPLES).any(|nth| {
                    let at = [row * SAMPLES + nth / SAMPLES, col * SAMPLES + nth % SAMPLES];
                    grid.get(at[0], at[1]) == Some(1)
                })
            };
            let from = |at: usize, all: usize| ((at as f64 - all as f64 / 2.0) / SIXTEENTHS) as f32;
            let places = (0..rows).flat_map(|row| (0..cols).map(move |col| (row, col)));
            let body: Vec<[f32; 2]> = places
                .filter(|(row, col)| taken(*row, *col))
                .map(|(row, col)| [from(col, cols), from(row, rows)])
                .collect();
            for name in &one.names {
                let name = name.to_ascii_lowercase();
                all.entry(name).or_insert_with(|| body.clone());
            }
        }
        Bodies(all)
    }

    /// The quarters of cells that a building takes.
    fn quarters(&self, building: &Building) -> BTreeSet<[i64; 2]> {
        let body = self.0.get(&building.model.to_ascii_lowercase());
        let across = local_x_axis(building.heading);
        let down = [across[1], -across[0]];
        let quarter = |[right, below]: &[f32; 2]| {
            [0, 1].map(|axis| {
                let off = f64::from(*right) * across[axis] + f64::from(*below) * down[axis];
                let at = building.at[axis] / CELL_UNITS as f64 + off;
                (at * QUARTERS as f64).floor() as i64
            })
        };
        body.into_iter().flatten().map(quarter).collect()
    }
}

/// A building that stands: the name of its type or its model, and where.
#[derive(Debug, Clone, PartialEq)]
pub struct Building {
    pub model: String,
    pub at: WorldPoint,
    pub heading: f64,
}

/// How high the ground under a building becomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Height {
    /// As at its middle, under all its cells: a field.
    Middle,
    /// As at the first corner of its cells.
    First,
    /// Half way between the lowest and the highest corner of its cells.
    Between,
}

impl Height {
    fn of(model: &str) -> Height {
        const FIELDS: [&str; 8] = [
            "farmcoffee",
            "farmcorn",
            "farmcotton",
            "farmgrain",
            "farmorchard",
            "farmrice",
            "farmrubber",
            "farmsugar",
        ];
        let model = model.to_ascii_lowercase();
        let country = ["farm", "logging", "oilwell"];
        if FIELDS.contains(&model.as_str()) {
            Height::Middle
        } else if model.ends_with("mine") || country.iter().any(|kind| model.starts_with(kind)) {
            Height::First
        } else {
            Height::Between
        }
    }
}

/// What was made flat, and for whom.
#[derive(Debug, Default)]
pub struct Levelled {
    known: HashSet<[i64; 2]>,
    held: HashSet<usize>,
    /// The corners that have changed, in their order: some more than once.
    pub corners: Vec<usize>,
}

impl Levelled {
    /// Takes note of buildings whose ground is flat already.
    pub fn know(&mut self, buildings: impl Iterator<Item = Building>) {
        let at = |one: Building| one.at.map(|at| at.round() as i64);
        self.known.extend(buildings.map(at));
    }

    /// Makes the ground flat under each building that was not there before. What is gone
    /// leaves its ground as it was made.
    pub fn build(
        &mut self,
        terrain: &mut TerrainLayer,
        bodies: &Bodies,
        buildings: impl Iterator<Item = Building>,
    ) {
        for building in buildings {
            if self.known.insert(building.at.map(|at| at.round() as i64)) {
                self.one(terrain, bodies, &building);
            }
        }
    }

    fn one(&mut self, terrain: &mut TerrainLayer, bodies: &Bodies, building: &Building) {
        let body = bodies.quarters(building);
        let cells: BTreeSet<[i64; 2]> = body
            .iter()
            .map(|at| at.map(|at| at.div_euclid(QUARTERS)))
            .collect();
        let range = |axis: usize| {
            let all = || cells.iter().map(|cell| cell[axis]);
            Some((all().min()?, all().max()? + 1))
        };
        let (Some((west, east)), Some((south, north))) = (range(0), range(1)) else {
            return;
        };
        let inside = |side: usize, low: i64, high: i64| low >= 0 && high < side as i64;
        if !inside(terrain.cols, west, east) || !inside(terrain.rows, south, north) {
            return;
        }
        let corner = |x: i64, z: i64| z as usize * terrain.cols + x as usize;
        let around = (south..=north).flat_map(|z| (west..=east).map(move |x| (x, z)));
        let around: Vec<usize> = around.map(|(x, z)| corner(x, z)).collect();
        // What stands in water has the ground that is there.
        if around.iter().any(|at| terrain.water[*at]) {
            return;
        }
        let how = Height::of(&building.model);
        let touched: BTreeSet<usize> = match how {
            Height::Middle => cells
                .iter()
                .flat_map(|[x, z]| [[*x, *z], [x + 1, *z], [*x, z + 1], [x + 1, z + 1]])
                .map(|[x, z]| corner(x, z))
                .collect(),
            _ => body
                .iter()
                .filter_map(|quarter| {
                    // The quarters on either side of a corner touch it.
                    let beside = quarter.map(|at| match at.rem_euclid(QUARTERS) {
                        0 => Some(at / QUARTERS),
                        3 => Some(at / QUARTERS + 1),
                        _ => None,
                    });
                    Some(corner(beside[0]?, beside[1]?))
                })
                .collect(),
        };
        let heights = &terrain.heights;
        // Where a neighbour's ground is flat already, it goes by that.
        let held: Vec<i64> = (around.iter())
            .filter(|at| self.held.contains(at))
            .map(|at| heights[*at])
            .collect();
        let height = match how {
            Height::Middle => heights[corner((west + east + 1) / 2, (south + north + 1) / 2)],
            _ if !held.is_empty() => held.iter().sum::<i64>() / held.len() as i64,
            Height::First => heights[corner(west, south)],
            Height::Between => {
                let all = || around.iter().map(|at| heights[*at]);
                (all().min().unwrap_or(0) + all().max().unwrap_or(0)) / 2
            }
        };
        for at in touched {
            if self.held.insert(at) && terrain.heights[at] != height {
                terrain.heights[at] = height;
                self.corners.push(at);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use client_core::scene::HEIGHT_FIXED_PER_UNIT;

    const SIDE: usize = 8;
    const UNIT: i64 = HEIGHT_FIXED_PER_UNIT;

    /// Ground that rises ten units a cell to the east, and thirty to the north.
    fn slope() -> TerrainLayer {
        let height = |at: usize| (10 * (at % SIDE) + 30 * (at / SIDE)) as i64 * UNIT;
        TerrainLayer {
            rows: SIDE,
            cols: SIDE,
            heights: (0..SIDE * SIDE).map(height).collect(),
            water: vec![false; SIDE * SIDE],
            by_cell: false,
        }
    }

    /// A body a cell wide in both ways.
    fn bodies(name: &str) -> Bodies {
        let part = |at: i32| at as f32 / 16.0;
        let all = (-8..8).flat_map(|x| (-8..8).map(move |z| [part(x), part(z)]));
        Bodies(HashMap::from([(name.to_string(), all.collect())]))
    }

    fn building(model: &str, at: [f64; 2]) -> Building {
        Building {
            model: model.to_string(),
            at: at.map(|at| at * CELL_UNITS as f64),
            heading: 0.0,
        }
    }

    fn made(model: &str, at: [f64; 2]) -> (Vec<usize>, Vec<i64>) {
        let (mut terrain, mut levelled) = (slope(), Levelled::default());
        let one = building(model, at);
        levelled.build(&mut terrain, &bodies(model), [one.clone(), one].into_iter());
        let heights = levelled
            .corners
            .iter()
            .map(|at| terrain.heights[*at] / UNIT);
        let heights = heights.collect();
        (levelled.corners, heights)
    }

    /// The corners under a building get one height, and by its kind another one.
    #[test]
    fn the_ground_is_flat_under_a_building() {
        // It lies in four cells about the corner (3, 3), and touches only that one.
        let (corners, heights) = made("coalmine", [3.0, 3.0]);
        assert_eq!((corners, heights), (vec![3 * SIDE + 3], vec![20 + 60]));
        // Half way it is as high as before.
        assert_eq!(made("church", [3.0, 3.0]).0, [0; 0]);
        // A field has all nine corners, of which the middle one stays.
        let (corners, heights) = made("farmgrain", [3.0, 3.0]);
        assert_eq!((corners.len(), heights), (8, vec![120; 8]));
    }

    /// A second building on a corner that is flat goes by that; what is in the water or
    /// beyond the map's edge changes nothing.
    #[test]
    fn neighbours_share_their_ground() {
        let (mut terrain, mut levelled) = (slope(), Levelled::default());
        let bodies = bodies("coalmine");
        let all = [[3.0, 3.0], [4.0, 3.0]].map(|at| building("coalmine", at));
        levelled.build(&mut terrain, &bodies, all.into_iter());
        assert_eq!(terrain.heights[3 * SIDE + 4], 80 * UNIT);
        let (mut terrain, mut levelled) = (slope(), Levelled::default());
        terrain.water[2 * SIDE + 2] = true;
        let all = [[3.0, 3.0], [0.2, 5.0]].map(|at| building("coalmine", at));
        levelled.build(&mut terrain, &bodies, all.into_iter());
        assert_eq!(terrain.heights, slope().heights);
    }
}
