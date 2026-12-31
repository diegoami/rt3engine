//! Barren land that trains sow as they pass (`docs/evidence/seven-maps-v1.md`): *Greenland
//! Growing* alone has it. Every train there is filled up to eight cars with seeders.

use std::collections::BTreeSet;
use std::fmt::Write;

use super::Session;
use crate::movement::Path;
use crate::track::{distance, Network, WorldPoint, TERRAIN_CELL_UNITS};

/// The original's trains have so many cars at the most.
pub(super) const FULL: usize = 8;
/// How far from a car the land is sown, in terrain cells (`0x0044e7d0`).
const REACH: f64 = 3.5;
/// Square miles that a cell counts for (`0x0042f8e4`).
const SQUARE_MILES: usize = 2;
/// How long a car is with its coupling, by where the original sows behind a train that stands at
/// the end of its line.
const CAR: f64 = 54.0;
/// The way is looked at so often, in cells.
const STEP: f64 = 0.25;

/// What a map says of its land: a boot input of a session.
#[derive(Debug, Clone, PartialEq)]
pub struct Barren {
    /// The cells of the ground, row by row: whether one can be sown, as open water cannot.
    pub cells: Vec<bool>,
    pub cols: usize,
    /// How much track the company that stands there may lay before any event says so. It can be
    /// under nothing: that is taken from what the first event gives.
    pub track_left: i32,
}

#[derive(Debug, Clone)]
pub(super) struct Seeding {
    barren: Barren,
    /// The cells that were sown.
    sown: Vec<bool>,
    count: usize,
    /// The stations a train has been to.
    visited: BTreeSet<usize>,
}

impl Seeding {
    /// Sows the land about a place, in terrain cells.
    fn sow(&mut self, [x, z]: [f64; 2]) {
        let cols = self.barren.cols;
        let rows = self.barren.cells.len() / cols.max(1);
        let span = |at: f64, most: usize| {
            let first = (at - REACH).trunc().max(0.0) as usize;
            let last = (at + REACH + 1.0).trunc().max(0.0) as usize;
            first..(last + 1).min(most)
        };
        for row in span(z, rows) {
            for col in span(x, cols) {
                let (dx, dz) = (col as f64 + 0.5 - x, row as f64 + 0.5 - z);
                let cell = row * cols + col;
                if dx * dx + dz * dz < REACH * REACH && self.barren.cells[cell] && !self.sown[cell]
                {
                    self.sown[cell] = true;
                    self.count += 1;
                }
            }
        }
    }
}

/// The track that goes on from a place in some direction, so long at the least: along the line
/// that lies there as far as it goes, and straight on from its end.
fn rest_of_line(network: &Network, at: WorldPoint, on: [f64; 2], long: f64) -> Vec<WorldPoint> {
    let mut line = vec![at];
    let towards = |a: WorldPoint, b: WorldPoint| {
        let gap = distance(a, b).max(1e-9);
        (b[0] - a[0]) / gap * on[0] + (b[1] - a[1]) / gap * on[1]
    };
    for path in network.paths() {
        let points = path.as_slice();
        let Some(here) = points.iter().position(|one| distance(*one, at) < 1.0) else {
            continue;
        };
        let onward = |next: &&WorldPoint| towards(at, **next) > 0.5;
        if points.get(here + 1).filter(onward).is_some() {
            line.extend(&points[here + 1..]);
        } else if here > 0 && Some(&points[here - 1]).filter(onward).is_some() {
            line.extend(points[..here].iter().rev());
        } else {
            continue;
        }
        break;
    }
    let (last, on) = match line.as_slice() {
        [.., a, b] => {
            let gap = distance(*a, *b).max(1e-9);
            (*b, [0, 1].map(|axis| (b[axis] - a[axis]) / gap))
        }
        _ => (at, on),
    };
    line.push([0, 1].map(|axis| last[axis] + on[axis] * long));
    line
}

/// The place so far along a line.
fn along(line: &[WorldPoint], mut far: f64) -> WorldPoint {
    for pair in line.windows(2) {
        let long = distance(pair[0], pair[1]);
        if far <= long {
            let part = far / long.max(1e-9);
            return [0, 1].map(|axis| pair[0][axis] + (pair[1][axis] - pair[0][axis]) * part);
        }
        far -= long;
    }
    line[line.len() - 1]
}

impl Session {
    /// Has trains sow the land of a map, a boot input: before any order, or `None`.
    pub fn with_seeding(mut self, barren: Barren) -> Option<Session> {
        let whole = barren.cols > 0 && barren.cells.len().is_multiple_of(barren.cols);
        if !self.orders.is_empty() || self.tick != 0 || !whole {
            return None;
        }
        self.seeding = Some(Box::new(Seeding {
            sown: vec![false; barren.cells.len()],
            barren,
            count: 0,
            visited: BTreeSet::new(),
        }));
        self.restart_track_limit();
        self.boot_digest.take();
        Some(self)
    }

    /// The land that trains have sown, in square miles. `None` where none is barren.
    pub fn seeded(&self) -> Option<usize> {
        Some(self.seeding.as_ref()?.count * SQUARE_MILES)
    }

    /// The cells that were sown, row by row, and how many are in a row, for a host.
    pub fn sown_cells(&self) -> Option<(&[bool], usize)> {
        let seeding = self.seeding.as_ref()?;
        Some((&seeding.sown, seeding.barren.cols))
    }

    /// How many stations a train has been to, in a game that counts them.
    pub(super) fn stations_visited(&self) -> Option<usize> {
        Some(self.seeding.as_ref()?.visited.len())
    }

    /// How much track a company that stands on a map of barren land has to begin with.
    pub(super) fn track_left_at_first(&self) -> Option<i32> {
        Some(self.seeding.as_ref()?.barren.track_left)
    }

    /// How many seeders fill up a train with so many other cars.
    pub fn seeders(&self, cars: usize) -> usize {
        match self.seeding {
            Some(_) => FULL.saturating_sub(cars),
            None => 0,
        }
    }

    /// Sows along the way of a train whose head went from one distance of its path to another,
    /// with so many seeders, the last of its cars, behind the others. Where it turns round its
    /// cars are beyond the place, on the rest of the track there.
    pub(super) fn sow_along(&mut self, path: &Path, [from, to]: [f64; 2], seeders: usize) {
        let angles = self.angles;
        let Some(seeding) = self.seeding.as_mut().filter(|_| seeders > 0) else {
            return;
        };
        let points = &path.points;
        let way = |a: usize, b: usize| {
            let by = [points[b][0] - points[a][0], points[b][1] - points[a][1]];
            let long = angles.length(by[0], by[1]).max(1e-9);
            by.map(|part| part / long)
        };
        // The middles of the first seeder and the last.
        let behind = |cars: usize| CAR * (cars as f64 + 0.5);
        let (first, last) = (behind(FULL + 1 - seeders), behind(FULL));
        let steps = ((last - first).max(0.0) / (STEP * TERRAIN_CELL_UNITS)).ceil() as usize;
        let passed = path.cumulative.partition_point(|there| *there < from);
        for (at, _) in (path.cumulative.iter().enumerate())
            .skip(passed)
            .take_while(|(_, there)| **there <= to)
        {
            let on = match at {
                _ if at + 1 >= points.len() => continue,
                0 => way(1, 0),
                _ => {
                    let (came, goes) = (way(at - 1, at), way(at, at + 1));
                    if came[0] * goes[0] + came[1] * goes[1] > -0.5 {
                        continue;
                    }
                    came
                }
            };
            let place = [points[at][0], points[at][1]];
            let rest = rest_of_line(&self.network, place, on, last);
            for step in 0..=steps {
                let far = first + (last - first) * step as f64 / steps.max(1) as f64;
                seeding.sow(along(&rest, far).map(|at| at / TERRAIN_CELL_UNITS));
            }
        }
        let (from, to) = ((from - last).max(0.0), to - first);
        if to < from {
            return;
        }
        let steps = ((to - from) / (STEP * TERRAIN_CELL_UNITS)).ceil().max(1.0);
        for step in 0..=steps as usize {
            let pose = path.pose_at(from + (to - from) * step as f64 / steps);
            let (a, b) = (pose.segment, (pose.segment + 1).min(points.len() - 1));
            let at =
                |axis: usize| points[a][axis] + (points[b][axis] - points[a][axis]) * pose.fraction;
            seeding.sow([at(0), at(1)].map(|at| at / TERRAIN_CELL_UNITS));
        }
    }

    pub(super) fn visit_station(&mut self, station: usize) {
        if let Some(seeding) = &mut self.seeding {
            seeding.visited.insert(station);
        }
    }

    pub(super) fn restart_seeding(&mut self) {
        if let Some(seeding) = &mut self.seeding {
            seeding.sown.fill(false);
            seeding.count = 0;
            seeding.visited.clear();
        }
    }

    /// The land and the stations for the digest: which cells they are follows from the way of
    /// the trains, so a sum over them is enough.
    pub(super) fn write_seeding(&self, out: &mut String) {
        let Some(seeding) = &self.seeding else {
            return;
        };
        let cells = seeding.sown.iter().enumerate().filter(|(_, sown)| **sown);
        let sum = cells.fold(0_u64, |sum, (cell, _)| {
            sum.rotate_left(5).wrapping_mul(0x100_0000_01b3) ^ cell as u64
        });
        writeln!(
            out,
            "seeded {} {sum:016x} {:?}",
            seeding.count, seeding.visited
        )
        .unwrap();
    }

    /// The boot input for the digest.
    pub(super) fn write_barren(&self, out: &mut String) {
        if let Some(seeding) = &self.seeding {
            let land = seeding.barren.cells.iter().filter(|one| **one).count();
            let (cols, left) = (seeding.barren.cols, seeding.barren.track_left);
            writeln!(out, "barren {land} {cols} {left}").unwrap();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seeding(cells: Vec<bool>, cols: usize) -> Seeding {
        Seeding {
            sown: vec![false; cells.len()],
            barren: Barren {
                cells,
                cols,
                track_left: -1,
            },
            count: 0,
            visited: BTreeSet::new(),
        }
    }

    /// A car sows each cell once whose middle is nearer than three and a half cells, and no
    /// water.
    #[test]
    fn a_car_sows_the_land_about_it_once() {
        let mut land = seeding(vec![true; 400], 20);
        land.sow([10.5, 10.5]);
        let sown: Vec<usize> = (0..20)
            .map(|row| {
                let row = &land.sown[row * 20..][..20];
                row.iter().filter(|one| **one).count()
            })
            .collect();
        assert_eq!(sown[7..=13], [3, 5, 7, 7, 7, 5, 3]);
        assert_eq!((land.count, sown.iter().sum::<usize>()), (37, 37));
        land.sow([10.5, 10.5]);
        assert_eq!(land.count, 37);
        land.sow([0.0, 0.0]);
        assert!(land.count > 37 && land.sown[0]);
        let mut wet = seeding((0..400).map(|cell| cell % 20 > 10).collect(), 20);
        wet.sow([10.5, 10.5]);
        assert_eq!(wet.count, 15);
    }

    /// Behind a station the cars stand on the track that goes on there, round its bends, and
    /// straight on where it ends.
    #[test]
    fn the_cars_of_a_train_that_turns_stand_on_the_rest_of_the_line() {
        let mut network = Network::default();
        let line = vec![[0.0, 0.0], [100.0, 0.0], [200.0, 0.0], [200.0, 100.0]];
        network.record(&crate::track::BuildTrackPath {
            points: line,
            joins: [None; 2],
        });
        let rest = rest_of_line(&network, [100.0, 0.0], [1.0, 0.0], 500.0);
        assert_eq!(along(&rest, 50.0), [150.0, 0.0]);
        assert_eq!(along(&rest, 150.0), [200.0, 50.0]);
        assert_eq!(along(&rest, 300.0), [200.0, 200.0]);
        let back = rest_of_line(&network, [100.0, 0.0], [-1.0, 0.0], 500.0);
        assert_eq!(along(&back, 150.0), [-50.0, 0.0]);
    }
}
