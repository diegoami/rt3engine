//! Where the open sea meets the land, and the waves that break there.

use std::collections::{HashMap, HashSet};

use client_core::scene::{TerrainLayer, CELL_UNITS};

/// How long a wave of the original's art is along the shore, and how far out it reaches,
/// in world units (by eye, on the original's pictures).
const WAVE_LONG: f64 = 260.0;
const WAVE_DEEP: f64 = 320.0;
/// How far up the shore it runs from where the water begins to show.
const WAVE_UP: f64 = 8.0;
/// Over so many of these pieces waves grow faint toward where there are none.
const FAINT: usize = 4;
/// The pieces a wave is laid in along the shore and across it.
const ALONG: usize = 4;
const ACROSS: usize = 3;
/// Water of fewer cells than this that does not reach the map's edge is a lake.
const LAKE: usize = 600;
/// Where the water is plain to see, as [`sea`] has it: there waves break.
const SHORE: f64 = 0.75;
/// The sea begins where of so many cells to each side this share is water, and is whole where
/// the other is. By eye beside the original's coast of *Britain*.
const ABOUT: usize = 3;
const BEGINS: [f64; 2] = [0.57, 0.95];

/// Which cells are open sea: water that is no river's, and no lake.
pub fn open_sea(terrain: &TerrainLayer, rivers: &[bool]) -> Vec<bool> {
    let (rows, cols) = (terrain.rows - 1, terrain.cols - 1);
    let sea = |at: usize| {
        let (row, col) = (at / cols, at % cols);
        let river = rivers.get(row * terrain.cols + col) == Some(&true);
        !river && terrain.wet(row, col).contains(&true)
    };
    let mut open = vec![false; rows * cols];
    let mut seen = vec![false; rows * cols];
    for start in 0..rows * cols {
        if seen[start] || !sea(start) {
            continue;
        }
        let (mut water, mut edge) = (vec![start], false);
        seen[start] = true;
        let mut next = 0;
        while let Some(&at) = water.get(next) {
            next += 1;
            let (row, col) = (at / cols, at % cols);
            edge |= row == 0 || col == 0 || row + 1 == rows || col + 1 == cols;
            let beside = [
                (row > 0).then(|| at - cols),
                (row + 1 < rows).then(|| at + cols),
                (col > 0).then(|| at - 1),
                (col + 1 < cols).then(|| at + 1),
            ];
            for near in beside.into_iter().flatten() {
                if !seen[near] && sea(near) {
                    seen[near] = true;
                    water.push(near);
                }
            }
        }
        if edge || water.len() >= LAKE {
            water.into_iter().for_each(|at| open[at] = true);
        }
    }
    open
}

/// How far each cell is sea, 0 to 1, where the shader has it begin at a half. Its bed is sand,
/// and lies bare in the corners of a bay, where little about is water; at a cape the water
/// comes up to the land. A strait is water however narrow, and so is a small lake.
pub fn sea(terrain: &TerrainLayer, rivers: &[bool]) -> Vec<f64> {
    let (rows, cols) = (terrain.rows - 1, terrain.cols - 1);
    let about = |at: usize, count: usize| at.saturating_sub(ABOUT)..=(at + ABOUT).min(count - 1);
    let each = |of: &dyn Fn(usize, usize) -> f64| -> Vec<f64> {
        (0..rows * cols)
            .map(|at| of(at / cols, at % cols))
            .collect()
    };
    let shares = each(&|row, col| {
        let (rows, cols) = (about(row, rows), about(col, cols));
        let count = rows.clone().count() * cols.clone().count();
        let wet = rows.flat_map(|row| cols.clone().map(move |col| (row, col)));
        let wet = wet.filter(|&(row, col)| terrain.wet(row, col).contains(&true));
        wet.count() as f64 / count as f64
    });
    each(&|row, col| {
        let at = row * cols + col;
        let river = rivers.get(row * terrain.cols + col) == Some(&true);
        if river || !terrain.wet(row, col).contains(&true) {
            return 0.0;
        }
        let near = about(row, rows).flat_map(|row| about(col, cols).map(move |col| (row, col)));
        let most = near.map(|(row, col)| shares[row * cols + col]);
        let share = shares[at] / most.fold(0.0, f64::max);
        let part = (share - BEGINS[0]) / (BEGINS[1] - BEGINS[0]);
        0.5 + 0.5 * part.clamp(0.0, 1.0)
    })
}

pub type Spot = [f64; 2];

fn wet_at(terrain: &TerrainLayer, at: Spot) -> bool {
    let [col, row] = at.map(|value| (value / CELL_UNITS as f64).floor());
    let inside = |value: f64, count: usize| value >= 0.0 && value < (count - 1) as f64;
    inside(col, terrain.cols)
        && inside(row, terrain.rows)
        && terrain.wet(row as usize, col as usize).contains(&true)
}

/// The lines where the open sea begins, in world units, with the sea on their left.
fn coasts(terrain: &TerrainLayer, rivers: &[bool]) -> Vec<Vec<Spot>> {
    let (rows, cols) = (terrain.rows - 1, terrain.cols - 1);
    let open = open_sea(terrain, rivers);
    let mut sea = sea(terrain, rivers);
    let shut = sea.iter_mut().zip(&open).filter(|(_, open)| !*open);
    shut.for_each(|(share, _)| *share = 0.0);
    // Between the middles of four cells, each in or out: the ends of the piece of shore
    // that crosses there, by the side it crosses, so that neighbours find each other.
    let cell = CELL_UNITS as f64;
    let mut next: HashMap<[i64; 2], ([i64; 2], [Spot; 2])> = HashMap::new();
    for row in 0..rows.saturating_sub(1) {
        for col in 0..cols.saturating_sub(1) {
            let share = [(0, 0), (0, 1), (1, 1), (1, 0)]
                .map(|(up, right)| sea[(row + up) * cols + col + right]);
            let wet = share.map(|share| share >= SHORE);
            let corner = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
            // Each side of the square, from one corner to the next; its key is its middle.
            let (r, c) = (2 * row as i64, 2 * col as i64);
            let keys = [[c + 1, r], [c + 2, r + 1], [c + 1, r + 2], [c, r + 1]];
            let cross = |side: usize| -> Spot {
                let (a, b) = (corner[side], corner[(side + 1) % 4]);
                let (one, other) = (share[side], share[(side + 1) % 4]);
                let part = (one - SHORE) / (one - other);
                let at = [a.0 + (b.0 - a.0) * part, a.1 + (b.1 - a.1) * part];
                [
                    (col as f64 + 0.5 + at[0]) * cell,
                    (row as f64 + 0.5 + at[1]) * cell,
                ]
            };
            for side in 0..4 {
                // Out of the water here: the shore comes in, and leaves where the walk round
                // the square comes back into it.
                if wet[side] && !wet[(side + 1) % 4] {
                    let back = (1..4)
                        .map(|by| (side + by) % 4)
                        .find(|&other| !wet[other] && wet[(other + 1) % 4]);
                    if let Some(back) = back {
                        next.insert(keys[side], (keys[back], [cross(side), cross(back)]));
                    }
                }
            }
        }
    }
    // The pieces one after the other, those that begin at the map's edge first.
    let ends: HashSet<[i64; 2]> = next.values().map(|(to, _)| *to).collect();
    let mut starts: Vec<[i64; 2]> = next.keys().copied().collect();
    starts.sort_unstable_by_key(|key| (ends.contains(key), *key));
    let mut lines = Vec::new();
    for start in starts {
        let mut line: Vec<Spot> = Vec::new();
        let mut at = start;
        while let Some((to, [from, end])) = next.remove(&at) {
            if line.is_empty() {
                line.push(from);
            }
            line.push(end);
            at = to;
        }
        if line.len() > 2 {
            lines.push(rounded(&line));
        }
    }
    lines
}

/// A line with its corners cut, three times over.
pub fn rounded(line: &[Spot]) -> Vec<Spot> {
    let mut line = line.to_vec();
    for _ in 0..3 {
        let mut round = vec![line[0]];
        for pair in line.windows(2) {
            for part in [0.25, 0.75] {
                round.push(
                    [0, 1].map(|axis| pair[0][axis] + (pair[1][axis] - pair[0][axis]) * part),
                );
            }
        }
        round.push(line[line.len() - 1]);
        line = round;
    }
    line
}

/// The points along a line, so far apart.
pub fn spaced(line: &[Spot], step: f64) -> Vec<Spot> {
    let mut points = vec![line[0]];
    let mut left = step;
    for pair in line.windows(2) {
        let by = [pair[1][0] - pair[0][0], pair[1][1] - pair[0][1]];
        let long = by[0].hypot(by[1]);
        let mut at = left;
        while at <= long {
            points.push([0, 1].map(|axis| pair[0][axis] + by[axis] * at / long));
            at += step;
        }
        left = at - long;
    }
    points
}

/// The waves along the open sea's shores, corners of seven numbers by threes: the place,
/// where it is on the picture of a wave (along the shore, and 0 at sea to 1 on it), how
/// far on in its time the wave is, and how much of it shows. Two rows lie half a wave
/// apart, for a wave thins out toward its ends.
pub fn waves(terrain: &TerrainLayer, rivers: &[bool], calm: &[bool]) -> Vec<f64> {
    let mut out = Vec::new();
    for line in coasts(terrain, rivers) {
        let points = spaced(&line, WAVE_LONG / ALONG as f64);
        let last = points.len() - 1;
        // Out to sea from each point, as the shore goes over some way about it.
        let out_to_sea: Vec<Spot> = (0..=last)
            .map(|at| {
                let (a, b) = (points[at.saturating_sub(3)], points[(at + 3).min(last)]);
                let by = [b[0] - a[0], b[1] - a[1]];
                let long = by[0].hypot(by[1]).max(1e-9);
                [-by[1] / long, by[0] / long]
            })
            .collect();
        // No wave breaks in a river's mouth, nor where the map has none. Toward it, and toward the end of a shore, they
        // grow faint.
        let closed = |at: usize| {
            let inland = |by: f64| [0, 1].map(|axis| points[at][axis] - out_to_sea[at][axis] * by);
            let calm = [0.0, 90.0, 180.0].iter().any(|by| {
                let [col, row] = inland(*by).map(|at| (at / CELL_UNITS as f64) as usize);
                col < terrain.cols && calm.get(row * terrain.cols + col) == Some(&true)
            });
            at == 0 || at == last || calm || wet_at(terrain, inland(210.0))
        };
        let closed: Vec<bool> = (0..=last).map(closed).collect();
        let shows: Vec<f64> = (0..=last)
            .map(|at| {
                let near =
                    |by: &usize| closed[at.saturating_sub(*by)] || closed[(at + by).min(last)];
                (0..FAINT).find(near).unwrap_or(FAINT) as f64 / FAINT as f64
            })
            .collect();
        let corner = |at: usize, across: usize| {
            let part = across as f64 / ACROSS as f64;
            let off = WAVE_DEEP - (WAVE_DEEP + WAVE_UP) * part;
            let [x, z] = [0, 1].map(|axis| points[at][axis] + out_to_sea[at][axis] * off);
            let height = raster3d::ground_at(terrain, x, z)?;
            Some(([x, height + 1.5, z], part, shows[at]))
        };
        for row in 0..2 {
            let first = row * ALONG / 2;
            for (nth, at) in (first..last).enumerate() {
                let from = (nth % ALONG) as f64 / ALONG as f64;
                let to = from + 1.0 / ALONG as f64;
                // A wave that has no whole length left is none.
                if nth - nth % ALONG + ALONG > last - first {
                    break;
                }
                if shows[at] == 0.0 && shows[at + 1] == 0.0 {
                    continue;
                }
                let phase = at as f64 * 0.013 + row as f64 * 0.5;
                for across in 0..ACROSS {
                    let four = [
                        (corner(at, across), from),
                        (corner(at + 1, across), to),
                        (corner(at + 1, across + 1), to),
                        (corner(at, across + 1), from),
                    ];
                    let [Some(a), Some(b), Some(c), Some(d)] = four.map(|(c, u)| c.map(|c| (c, u)))
                    else {
                        continue;
                    };
                    for (([x, y, z], v, shows), u) in [a, b, c, a, c, d] {
                        out.extend([x, y, z, u, v, phase, shows]);
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIDE: usize = 41;

    /// Water where `wet` says, by row and column.
    fn country(wet: impl Fn(usize, usize) -> bool) -> TerrainLayer {
        let water = (0..SIDE * SIDE).map(|at| wet(at / SIDE, at % SIDE));
        TerrainLayer {
            rows: SIDE,
            cols: SIDE,
            heights: vec![0; SIDE * SIDE],
            water: water.collect(),
            by_cell: true,
        }
    }

    /// The corners of the waves: where each is, and how far in on the wave's picture.
    fn corners(terrain: &TerrainLayer, rivers: &[bool]) -> Vec<(Spot, f64)> {
        let waves = waves(terrain, rivers, &[]);
        assert_eq!(waves.len() % 21, 0, "corners of seven numbers, by threes");
        let corner = |one: &[f64]| ([one[0], one[2]], one[4]);
        waves.chunks(7).map(corner).collect()
    }

    #[test]
    fn waves_lie_along_the_shore_and_come_in_from_the_sea() {
        // The sea is in the south: ten rows of cells.
        let terrain = country(|row, _| row < 10);
        let all = corners(&terrain, &[]);
        // Of the seven rows about the second from the land five are water, about the third six.
        let level = |row: usize| sea(&terrain, &[])[row * (SIDE - 1) + 20];
        assert!(level(10) == 0.0 && level(9) < 0.52 && level(6) == 1.0);
        let part = (SHORE - level(8)) / (level(7) - level(8));
        assert!((0.0..1.0).contains(&part), "{part}");
        let shore = (8.5 - part) * CELL_UNITS as f64;
        assert!(!all.is_empty());
        for ([_, z], v) in &all {
            let out = shore - z;
            let wanted = WAVE_DEEP - (WAVE_DEEP + WAVE_UP) * v;
            assert!((out - wanted).abs() < 1.0, "{out} out at {v}");
        }
        let across =
            |pick: fn(f64, f64) -> f64, from| all.iter().map(|(at, _)| at[0]).fold(from, pick);
        let wide = across(f64::max, 0.0) - across(f64::min, f64::MAX);
        assert!(wide > 0.8 * SIDE as f64 * CELL_UNITS as f64, "{wide}");
        // The other way round they come from the north.
        let north = corners(&country(|row, _| row >= 30), &[]);
        let sea_side = north.iter().filter(|(_, v)| *v == 0.0);
        assert!(sea_side.map(|(at, _)| at[1]).fold(f64::MAX, f64::min) > 30.0 * 92.0);
    }

    /// Sand lies bare in the corner of a bay, and at a cape the water comes near; a narrow
    /// strait is water, and so is a small lake.
    #[test]
    fn the_sea_begins_farther_out_in_a_bay() {
        let of = |terrain: &TerrainLayer, row: usize, col: usize| {
            sea(terrain, &[])[row * (SIDE - 1) + col]
        };
        let bay = country(|row, col| row < 20 && col < 20);
        let cape = country(|row, col| row < 20 || col < 20);
        let straight = country(|row, _| row < 20);
        let [bay, coast] = [&bay, &straight].map(|terrain| of(terrain, 17, 17));
        assert!(bay < 0.75 && coast > 0.85, "{bay} in the corner, {coast}");
        assert!(of(&cape, 19, 19) > 0.7, "{}", of(&cape, 19, 19));
        assert_eq!(of(&cape, 25, 25), 0.0, "never on land");
        let strait = country(|row, _| row.abs_diff(20) < 2);
        assert!(of(&strait, 20, 20) > 0.95);
        let lake = country(|row, col| row.abs_diff(20) < 2 && col.abs_diff(20) < 2);
        assert!(of(&lake, 20, 20) > 0.95 && of(&lake, 20, 24) == 0.0);
    }

    #[test]
    fn no_wave_breaks_where_the_map_has_none() {
        let terrain = country(|row, _| row < 10);
        let calm: Vec<bool> = (0..SIDE * SIDE)
            .map(|at| (8..12).contains(&(at / SIDE)) && at % SIDE < 20)
            .collect();
        let shown = waves(&terrain, &[], &calm);
        let shown = shown.chunks(7).filter(|one| one[6] > 0.0);
        let first = shown.map(|one| one[0]).fold(f64::MAX, f64::min);
        assert!(
            first > 20.0 * CELL_UNITS as f64 && first < 25.0 * CELL_UNITS as f64,
            "{first}"
        );
    }

    #[test]
    fn an_island_has_waves_round_it_and_a_lake_has_none() {
        let round = |row: usize, col: usize| row.abs_diff(20) < 5 && col.abs_diff(20) < 5;
        let island = corners(&country(|row, col| !round(row, col)), &[]);
        let middle = 20.5 * CELL_UNITS as f64;
        for quarter in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]] {
            let there = |at: &Spot| {
                (0..2).all(|axis| {
                    let by = (at[axis] - middle) * quarter[axis];
                    quarter[axis] == 0.0 || by > 300.0
                })
            };
            assert!(island.iter().any(|(at, _)| there(at)), "{quarter:?}");
        }
        assert!(corners(&country(round), &[]).is_empty(), "a lake");
    }

    #[test]
    fn no_wave_breaks_in_a_river_nor_across_its_mouth() {
        let river = |row: usize, col: usize| row >= 10 && col.abs_diff(20) < 3;
        let terrain = country(|row, col| row < 10 || river(row, col));
        let rivers: Vec<bool> = (0..SIDE * SIDE)
            .map(|at| river(at / SIDE, at % SIDE))
            .collect();
        let all = corners(&terrain, &rivers);
        assert!(!all.is_empty());
        let shown = waves(&terrain, &rivers, &[]);
        let shown = shown.chunks(7).map(|one| ([one[0], one[2]], one[6]));
        for ([x, z], shows) in shown {
            if shows == 0.0 {
                continue;
            }
            let in_mouth = (x / CELL_UNITS as f64 - 20.5).abs() < 0.8;
            assert!(!in_mouth && z < 11.0 * CELL_UNITS as f64, "({x}, {z})");
        }
    }

    #[test]
    fn a_map_without_a_sea_has_no_waves() {
        assert!(waves(&country(|_, _| false), &[], &[]).is_empty());
        assert!(waves(&country(|_, _| true), &[], &[]).is_empty());
    }
}
