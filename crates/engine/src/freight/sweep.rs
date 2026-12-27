//! Running the cells' clock: which cells are updated when, in what order the
//! random numbers are drawn, and which thread works on what.
//!
//! One update of a cell depends on those before it only through prices and
//! stocks of the same cargo and through the one stream of random numbers. How
//! many are drawn depends on the demands alone, which no price moves. So a
//! sweep draws all of its numbers first, and the planes ([`Plane`]) then run
//! through it one by one or side by side. The result is the same to the bit.

use std::cell::Cell;
use std::sync::OnceLock;

use super::cells::{self, Around, Far, Plane};
use super::Freight;

/// One update of a cell.
pub(super) struct Visit {
    pub cell: u32,
    /// The quarter-day it is updated in.
    pub quarter: u64,
    /// The highest edge it looks over.
    pub limit: i32,
    /// The directions it can look in, next to it and four cells away.
    pub near: u8,
    pub far: u8,
    /// A station stands in it.
    pub stop: bool,
}

/// What a demand fades to at a visit.
pub(super) struct Fade {
    pub visit: u32,
    pub lane: u8,
    pub left: u16,
}

/// Visits below which another thread takes longer to start than to help.
const WORTH_A_THREAD: usize = 1_500;

thread_local! {
    static ALONE: Cell<bool> = const { Cell::new(false) };
}

/// Whether what this thread runs from now on keeps to it, for work beside something that
/// must not be held up. It comes to the same.
pub fn keep_to_one_core(alone: bool) {
    ALONE.set(alone);
}

fn threads() -> usize {
    if ALONE.get() {
        return 1;
    }
    static THREADS: OnceLock<usize> = OnceLock::new();
    *THREADS.get_or_init(|| std::thread::available_parallelism().map_or(1, usize::from))
}

impl Freight {
    /// The cells updated in the quarter-days from `from` up to `to`, which are
    /// of one week (`0x00450030`). No cell comes twice in a week.
    fn visits(&self, from: u64, to: u64) -> Vec<(usize, u64)> {
        let mut cells = Vec::new();
        for quarter in from..to {
            let day = (quarter % super::QUARTERS_A_MONTH / 4) as usize + 1;
            for cell in ((quarter as usize + 1) % 4..self.map.ground.cells()).step_by(4) {
                if usize::from(self.turn[cell % 256]) == day % 14 {
                    cells.push((cell, quarter));
                }
            }
        }
        cells
    }

    /// Updates the cells of some quarter-days of one week.
    pub(super) fn sweep(&mut self, from: u64, to: u64) {
        let warm = self.warming_up();
        let ground = &self.map.ground;
        let mut visits = Vec::new();
        let mut fades: Vec<Vec<Fade>> = self.planes.iter().map(|_| Vec::new()).collect();
        for (number, (cell, quarter)) in self.visits(from, to).into_iter().enumerate() {
            let mut wanted = self.wanted[cell] & self.active;
            while wanted != 0 {
                let cargo = wanted.trailing_zeros() as usize;
                wanted &= wanted - 1;
                let (plane, lane) = self.place[cargo];
                let demand = self.planes[plane].demand[cell][lane];
                let left = cells::fade(demand, || self.rng.between(0, 24));
                if left == 0 {
                    self.wanted[cell] &= !(1 << cargo);
                }
                fades[plane].push(Fade {
                    visit: number as u32,
                    lane: lane as u8,
                    left,
                });
            }
            let limit = cells::look_limit(self.rng.between(1000, 30_000));
            let mut near = 0;
            for (way, edge) in ground.edges[cell].iter().enumerate() {
                near |= u8::from(i32::from(*edge) <= limit) << way;
            }
            visits.push(Visit {
                cell: cell as u32,
                quarter,
                limit,
                near: near & self.open[cell],
                far: if warm { ground.far[cell] } else { 0 },
                stop: self.stops.any_in(cell),
            });
        }

        let around = Around {
            ground,
            stops: &self.stops,
        };
        let mut open = Vec::new();
        let mut planes = self.planes.iter_mut().zip(&fades);
        if warm {
            // The first plane has the cargoes the far looks depend on.
            if let Some((plane, fades)) = planes.next() {
                plane.sweep(around, &visits, fades, &mut Far::Lead(&mut open));
            }
        }
        let run = |(plane, fades): (&mut Plane, &Vec<Fade>)| {
            let mut far = if warm { Far::Read(&open) } else { Far::None };
            plane.sweep(around, &visits, fades, &mut far);
        };
        let mut planes: Vec<_> = planes
            .filter(|(plane, _)| plane.rates.active != 0)
            .collect();
        if visits.len() < WORTH_A_THREAD || threads() < 2 || planes.len() < 2 {
            planes.into_iter().for_each(run);
            return;
        }
        let share = planes.len().div_ceil(threads());
        std::thread::scope(|scope| {
            while planes.len() > share {
                let part = planes.split_off(planes.len() - share);
                scope.spawn(|| part.into_iter().for_each(run));
            }
            planes.into_iter().for_each(run);
        });
    }
}
