//! The rivers as ribbons. The map marks the cells of a river in a band some cells wide; the
//! original draws a narrow stream along its middle.

use client_core::scene::{TerrainLayer, CELL_UNITS};

use crate::shore::{open_sea, rounded, spaced, Spot};

/// How wide a stream is, in world units (by eye, on the original's pictures), and how much
/// longer a piece of its art is than wide.
const WIDE: f64 = 94.0;
const PIECE: f64 = 8.0;
/// It is laid in steps so long, and in so many strips across.
const STEP: f64 = 30.0;
const ACROSS: usize = 4;
/// A side arm shorter than this, in cells, is no river but a bulge of the band.
const LEAST_ARM: usize = 5;
/// How many cells a stream goes on over land to come to the sea.
const TO_SEA: usize = 4;

/// How far about a cell, in cells, it is asked whether a river's band runs in the sea there.
const ABOUT: usize = 5;

/// The rivers on land. The map's bands run on into the sea, and there they are sea: where
/// more of what is about a cell, but for the bands, is open sea than land.
pub fn on_land(terrain: &TerrainLayer, rivers: &[bool]) -> Vec<bool> {
    let (rows, cols) = (terrain.rows - 1, terrain.cols - 1);
    let sea = open_sea(terrain, rivers);
    let mut inland = rivers.to_vec();
    for row in 0..rows {
        for col in 0..cols {
            let at = row * terrain.cols + col;
            if rivers.get(at) != Some(&true) {
                continue;
            }
            let (mut wet, mut dry) = (0, 0);
            for r in row.saturating_sub(ABOUT)..=(row + ABOUT).min(rows - 1) {
                for c in col.saturating_sub(ABOUT)..=(col + ABOUT).min(cols - 1) {
                    if rivers.get(r * terrain.cols + c) != Some(&true) {
                        match sea[r * cols + c] {
                            true => wet += 1,
                            false => dry += 1,
                        }
                    }
                }
            }
            inland[at] = wet <= dry;
        }
    }
    inland
}

/// The cells of a line, and whether its two ends are free.
type Line = (Vec<(i64, i64)>, [bool; 2]);

/// Marks on a grid of cells, `false` beyond its edges.
struct Marks {
    rows: usize,
    cols: usize,
    on: Vec<bool>,
}

/// The eight cells about one, in a round that begins in the north.
const ROUND: [(i64, i64); 8] = [
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
];

impl Marks {
    fn index(&self, (row, col): (i64, i64)) -> Option<usize> {
        let inside = row >= 0 && col >= 0 && row < self.rows as i64 && col < self.cols as i64;
        inside.then(|| row as usize * self.cols + col as usize)
    }

    fn has(&self, at: (i64, i64)) -> bool {
        self.index(at).is_some_and(|index| self.on[index])
    }

    fn round(&self, (row, col): (i64, i64)) -> [bool; 8] {
        ROUND.map(|(up, right)| self.has((row + up, col + right)))
    }

    fn place(&self, index: usize) -> (i64, i64) {
        ((index / self.cols) as i64, (index % self.cols) as i64)
    }

    /// Takes cells off the edges, from two sides in turn, until lines are left that are a
    /// cell wide and as connected as the bands were (Zhang and Suen's thinning).
    fn thin(&mut self) {
        loop {
            let mut gone = false;
            for turn in 0..2 {
                let off: Vec<usize> = (0..self.on.len())
                    .filter(|&index| self.on[index])
                    .filter(|&index| {
                        let round = self.round(self.place(index));
                        let many = round.iter().filter(|on| **on).count();
                        let begins = (0..8).filter(|&at| !round[at] && round[(at + 1) % 8]);
                        let [north, _, east, _, south, _, west, _] = round;
                        let sides = match turn {
                            0 => !(north && east && south) && !(east && south && west),
                            _ => !(north && east && west) && !(north && south && west),
                        };
                        (2..=6).contains(&many) && begins.count() == 1 && sides
                    })
                    .collect();
                gone |= !off.is_empty();
                off.into_iter().for_each(|index| self.on[index] = false);
            }
            if !gone {
                return;
            }
        }
    }

    /// The cells a line goes on to from one: those beside it, and those at a corner that
    /// none beside it leads to.
    fn onward(&self, at: (i64, i64)) -> Vec<(i64, i64)> {
        let round = self.round(at);
        (0..8)
            .filter(|&way| round[way])
            .filter(|&way| way % 2 == 0 || !(round[way - 1] || round[(way + 1) % 8]))
            .map(|way| (at.0 + ROUND[way].0, at.1 + ROUND[way].1))
            .collect()
    }

    /// The lines between ends and forks, each with whether its two ends are free.
    fn lines(&self) -> Vec<Line> {
        let ways: Vec<Vec<(i64, i64)>> = (0..self.on.len())
            .map(|index| match self.on[index] {
                true => self.onward(self.place(index)),
                false => Vec::new(),
            })
            .collect();
        let of = |at: (i64, i64)| self.index(at).map_or(&[][..], |index| &ways[index]);
        let mut walked = std::collections::HashSet::new();
        let mut lines = Vec::new();
        let (nodes, rounds): (Vec<usize>, Vec<usize>) = (0..self.on.len())
            .filter(|&index| self.on[index])
            .partition(|&index| ways[index].len() != 2);
        // What has neither end nor fork is a ring, and begins anywhere.
        for start in nodes
            .into_iter()
            .chain(rounds)
            .map(|index| self.place(index))
        {
            for &first in of(start) {
                if walked.contains(&(start, first)) || walked.contains(&(first, start)) {
                    continue;
                }
                let mut line = vec![start, first];
                walked.insert((start, first));
                while let [a, b] = *of(line[line.len() - 1]) {
                    let next = if a == line[line.len() - 2] { b } else { a };
                    if next == start || walked.contains(&(line[line.len() - 1], next)) {
                        break;
                    }
                    walked.insert((line[line.len() - 1], next));
                    line.push(next);
                }
                let free = [line[0], line[line.len() - 1]].map(|end| of(end).len() < 2);
                lines.push((line, free));
            }
        }
        lines
    }
}

/// How many steps an arm runs on where it meets others, so that they flow together.
const RUN_ON: usize = 3;

/// The middle lines of the map's rivers, in world units, each led on to the sea where it
/// is near, and whether its two ends are free: they meet no other's.
fn streams(terrain: &TerrainLayer, rivers: &[bool]) -> Vec<(Vec<Spot>, [bool; 2])> {
    let (rows, cols) = (terrain.rows - 1, terrain.cols - 1);
    let on =
        (0..rows * cols).map(|at| rivers.get(at / cols * terrain.cols + at % cols) == Some(&true));
    let mut marks = Marks {
        rows,
        cols,
        on: on.collect(),
    };
    if !marks.on.contains(&true) {
        return Vec::new();
    }
    let sea = Marks {
        rows,
        cols,
        on: open_sea(terrain, rivers),
    };
    marks.thin();
    let middle = |(row, col): (i64, i64)| [col, row].map(|v| (v as f64 + 0.5) * CELL_UNITS as f64);
    let mut streams = Vec::new();
    for (line, free) in marks.lines() {
        let bulge = line.len() < LEAST_ARM && free.contains(&true);
        if bulge {
            continue;
        }
        let mut line: Vec<Spot> = line.into_iter().map(middle).collect();
        for is_free in free.into_iter().rev() {
            // The last end is led on first, and then, turned about, the first.
            if is_free {
                lead_on(&mut line, &sea);
            }
            line.reverse();
        }
        streams.push((smooth(&line), free));
    }
    streams
}

/// Leads the end of a line on the way it went, if that comes to the sea.
fn lead_on(line: &mut Vec<Spot>, sea: &Marks) {
    let cell = CELL_UNITS as f64;
    let end = line[line.len() - 1];
    let from = line[line.len().saturating_sub(5)];
    let by = [end[0] - from[0], end[1] - from[1]];
    let long = by[0].hypot(by[1]).max(1e-9);
    let on = |steps: usize| [0, 1].map(|axis| end[axis] + by[axis] / long * cell * steps as f64);
    let wet = |at: Spot| sea.has(((at[1] / cell).floor() as i64, (at[0] / cell).floor() as i64));
    // Two steps into it, that the stream ends in the water.
    if let Some(first) = (0..=TO_SEA).find(|&steps| wet(on(steps))) {
        line.extend((1..=first + 2).map(on));
    }
}

/// A line of cells without its stairs: each point goes to the middle of those about it.
fn smooth(line: &[Spot]) -> Vec<Spot> {
    let last = line.len() - 1;
    let mut line = line.to_vec();
    for _ in 0..3 {
        let before = line.clone();
        for at in 1..last {
            line[at] = [0, 1].map(|axis| {
                (before[at - 1][axis] + 2.0 * before[at][axis] + before[at + 1][axis]) / 4.0
            });
        }
    }
    rounded(&line)
}

/// The points of a stream, `STEP` apart. Where it meets others it runs on a little.
fn points(line: &[Spot], free: [bool; 2]) -> Vec<Spot> {
    let mut points = spaced(line, STEP);
    for is_free in free.into_iter().rev() {
        let last = points.len() - 1;
        if let (false, Some(before)) = (is_free, last.checked_sub(1)) {
            let (from, end) = (points[before], points[last]);
            let by = [end[0] - from[0], end[1] - from[1]];
            let long = by[0].hypot(by[1]).max(1e-9);
            let on =
                |nth: usize| [0, 1].map(|axis| end[axis] + by[axis] / long * STEP * nth as f64);
            points.extend((1..=RUN_ON).map(on));
        }
        points.reverse();
    }
    points
}

/// Where the streams of a map's rivers run: points along their middles, no farther apart than
/// a third of a stream's width.
pub fn course(terrain: &TerrainLayer, rivers: &[bool]) -> Vec<Spot> {
    if terrain.rows < 2 || terrain.cols < 2 {
        return Vec::new();
    }
    let streams = streams(terrain, &on_land(terrain, rivers));
    streams
        .iter()
        .flat_map(|(line, free)| points(line, *free))
        .collect()
}

/// The streams, corners of seven numbers by threes: the place, where it is on the stream's
/// art (across, and along in pieces), nothing, and how much of it shows: less where it
/// ends.
pub fn ribbons(terrain: &TerrainLayer, rivers: &[bool]) -> Vec<f64> {
    let mut out = Vec::new();
    for (line, free) in streams(terrain, rivers) {
        let points = points(&line, free);
        let last = points.len() - 1;
        // A source begins slowly; an arm of a fork is whole up to it.
        let faint = free.map(|free| if free { 4.0 } else { 2.0 });
        let row = |at: usize| -> Option<Vec<[f64; 7]>> {
            let (a, b) = (points[at.saturating_sub(1)], points[(at + 1).min(last)]);
            let by = [b[0] - a[0], b[1] - a[1]];
            let long = by[0].hypot(by[1]).max(1e-9);
            (0..=ACROSS)
                .map(|across| {
                    let part = across as f64 / ACROSS as f64;
                    let off = (part - 0.5) * WIDE;
                    let x = points[at][0] - by[1] / long * off;
                    let z = points[at][1] + by[0] / long * off;
                    let height = raster3d::ground_at(terrain, x, z)?;
                    let along = at as f64 * STEP / (WIDE * PIECE);
                    let shows = (at as f64 / faint[0]).min((last - at) as f64 / faint[1]);
                    let shows = shows.min(1.0);
                    Some([x, height + 1.0, z, part, along, 0.0, shows])
                })
                .collect()
        };
        let mut before = row(0);
        for at in 1..=last {
            let now = row(at);
            if let (Some(a), Some(b)) = (&before, &now) {
                for across in 0..ACROSS {
                    let (p, q) = (across, across + 1);
                    for corner in [a[p], a[q], b[q], a[p], b[q], b[p]] {
                        out.extend(corner);
                    }
                }
            }
            before = now;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIDE: usize = 61;
    const CELL: f64 = CELL_UNITS as f64;

    /// A map with the sea south of row 15, and a river where `river` says.
    fn country(river: impl Fn(usize, usize) -> bool) -> (TerrainLayer, Vec<bool>) {
        let rivers: Vec<bool> = (0..SIDE * SIDE)
            .map(|at| river(at / SIDE, at % SIDE))
            .collect();
        let water = (0..SIDE * SIDE)
            .map(|at| at / SIDE < 15 || rivers[at])
            .collect();
        let terrain = TerrainLayer {
            rows: SIDE,
            cols: SIDE,
            heights: vec![0; SIDE * SIDE],
            water,
            by_cell: true,
        };
        (terrain, rivers)
    }

    /// A band four cells wide from the north to within the sea.
    fn band(row: usize, col: usize) -> bool {
        (6..50).contains(&row) && (28..32).contains(&col)
    }

    #[test]
    fn a_band_becomes_one_stream_along_its_middle_that_comes_to_the_sea() {
        let (terrain, rivers) = country(band);
        let inland = on_land(&terrain, &rivers);
        assert!(!inland[8 * SIDE + 30], "the band in the sea is sea");
        assert!(inland[30 * SIDE + 30], "and on land it is a river");
        let all = streams(&terrain, &inland);
        assert_eq!(all.len(), 1);
        let (line, free) = &all[0];
        assert_eq!(*free, [true; 2]);
        for [x, _] in line {
            assert!(
                (x - 30.0 * CELL).abs() < 0.8 * CELL,
                "{x} is not the middle"
            );
        }
        let ends = [line[0][1], line[line.len() - 1][1]];
        let (south, north) = (ends[0].min(ends[1]), ends[0].max(ends[1]));
        assert!(south < 15.0 * CELL && south > 9.0 * CELL, "{south}");
        assert!(north > 45.0 * CELL, "{north}");
    }

    #[test]
    fn a_ribbon_is_as_wide_as_said_and_fades_at_its_ends() {
        let (terrain, rivers) = country(band);
        let ribbon = ribbons(&terrain, &on_land(&terrain, &rivers));
        assert_eq!(ribbon.len() % 21, 0);
        let near = |one: &&[f64]| (one[2] - 30.0 * CELL).abs() < STEP;
        let across: Vec<f64> = ribbon.chunks(7).filter(near).map(|one| one[0]).collect();
        let [low, high] =
            [f64::min, f64::max].map(|pick| across.iter().copied().reduce(pick).unwrap());
        assert!((high - low - WIDE).abs() < 6.0, "{low} to {high}");
        assert!(ribbon.chunks(7).any(|one| one[6] == 0.0));
        assert!(ribbon.chunks(7).any(|one| one[6] == 1.0));
    }

    #[test]
    fn two_rivers_that_meet_stay_joined() {
        let arm = |row: usize, col: usize| row >= 30 && (row + col).abs_diff(60) < 3;
        let (terrain, rivers) = country(|row, col| band(row, col) || arm(row, col));
        let all = streams(&terrain, &on_land(&terrain, &rivers));
        assert!(all.len() >= 3, "{} pieces", all.len());
        // Each piece ends at the sea, at a source, or where another one ends.
        let ends: Vec<Spot> = all
            .iter()
            .flat_map(|(line, _)| [line[0], line[line.len() - 1]])
            .collect();
        let lone = ends.iter().enumerate().filter(|(at, end)| {
            let meets = |(other, to): (usize, &Spot)| {
                other != *at && (to[0] - end[0]).hypot(to[1] - end[1]) < 2.0 * CELL
            };
            !ends.iter().enumerate().any(meets)
        });
        assert!(lone.count() <= 4);
        // Where they meet there is water, and at its full strength.
        let ribbon = ribbons(&terrain, &on_land(&terrain, &rivers));
        let joined = all.iter().find_map(|(line, free)| {
            let at = free.iter().position(|free| !free)?;
            Some(line[[0, line.len() - 1][at]])
        });
        let fork = joined.expect("a fork");
        let strong =
            |one: &[f64]| one[6] == 1.0 && (one[0] - fork[0]).hypot(one[2] - fork[1]) < 40.0;
        assert!(
            ribbon.chunks(7).any(strong),
            "the arms fade before the fork"
        );
    }

    #[test]
    fn a_map_without_rivers_has_none() {
        let (terrain, rivers) = country(|_, _| false);
        assert!(ribbons(&terrain, &rivers).is_empty());
        assert!(ribbons(&terrain, &[]).is_empty());
        assert!(on_land(&terrain, &[]).is_empty());
        assert!(course(&terrain, &rivers).is_empty());
        let (terrain, rivers) = country(band);
        let all = course(&terrain, &rivers);
        assert!(all
            .iter()
            .all(|[x, _]| (x - 30.0 * CELL).abs() < 0.8 * CELL));
        assert!(all.len() > 80, "{}", all.len());
    }
}
