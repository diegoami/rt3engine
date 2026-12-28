//! Stations: what they sell from the cells around them, and what they remember
//! of the prices their trains could fetch
//! (`docs/evidence/train-cargo-v1.md`).

use super::cells::{bits, Plane};
use super::ground::{Ground, CELL_SIDE};
use super::{Freight, FreightError, MAX_PRICE, PRICE_UNIT, QUARTERS_A_MONTH};

/// How far from its centre the cells of a small, a medium and a large station
/// may be, in cells (`0x0047f320`).
const REACH: [f64; 3] = [1.25, 2.0, 3.0];
/// The size of a station that names none.
const SMALL: usize = 0;
pub(super) const LARGE: usize = 2;
/// Loads a station must have of a cargo before a train looks at it.
pub const LEAST_LOADS: f32 = 0.5;
/// Months a cargo's last destination holds the station's price down.
const HELD_FOR: u64 = 24 * QUARTERS_A_MONTH;
/// Months after which a station forgets what no train asked for.
const REMEMBERED_FOR: u64 = 48 * QUARTERS_A_MONTH;
/// Draws no greater than this count as none.
const LEAST_DRAW: f32 = 0.01;
/// The lowest price a destination holds the station's to.
const LEAST_HELD: i32 = 4_000;

/// What a station remembers of a cargo.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Memory {
    /// Loads its trains could have taken, fading by the month.
    pub draw: f32,
    /// What they could have sold for, in dollars.
    pub fetch: f32,
    /// The quarter-day a train last asked for it.
    pub asked: i64,
    /// The station a train last took it to, and when.
    pub sent: Option<(usize, i64)>,
}

impl Memory {
    /// Adds loads a train could have taken to where they fetch `price`. A
    /// better price than the one remembered weighs three times.
    fn note(&mut self, loads: f32, price: f32) {
        self.draw += loads;
        let weight = if self.fetch < price {
            loads * 3.0
        } else {
            loads
        };
        let all = f64::from(self.draw + weight).max(0.1);
        let worth =
            f64::from(weight) * f64::from(price) + f64::from(self.draw) * f64::from(self.fetch);
        self.fetch = (worth / all) as f32;
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Stop {
    pub id: usize,
    /// Its place in terrain cells.
    pub x: f64,
    pub z: f64,
    pub cell: usize,
    /// 0 small, 1 medium, 2 large.
    pub size: usize,
    /// The cells it sells from, nearest first by the way goods take there.
    pub cells: Vec<(usize, f32)>,
    /// By cargo.
    pub memory: Vec<Memory>,
}

impl Stop {
    fn new(ground: &Ground, cargoes: usize, id: usize, at: [f64; 2], size: usize) -> Option<Stop> {
        let [x, z] = at;
        Some(Stop {
            id,
            x,
            z,
            cell: ground.cell_at(x, z)?,
            size,
            cells: reach(ground, x, z, size),
            memory: vec![Memory::default(); cargoes],
        })
    }
}

/// The middle of what a station of a size sells from, in cells. A small one's place counts to
/// the middle of a quarter of a cell, the others' to the middle of the cell.
fn middle(at: [f64; 2], size: usize) -> [f64; 2] {
    let side = CELL_SIDE as f64;
    at.map(|at| match size {
        SMALL => (at / side * 2.0).floor() * 0.5 + 0.25,
        _ => (at / side).floor() + 0.5,
    })
}

/// The cells a station of a size sells from.
pub(super) fn reach(ground: &Ground, x: f64, z: f64, size: usize) -> Vec<(usize, f32)> {
    let side = CELL_SIDE as f64;
    let reach = REACH[size];
    let [x, z] = middle([x, z], size);
    let Some(home) = ground.cell_at(x * side, z * side) else {
        return Vec::new();
    };
    let mut cells: Vec<(usize, f32)> = (0..ground.cells())
        .filter(|cell| {
            let (col, row) = (cell % ground.cols, cell / ground.cols);
            let (dx, dz) = (col as f64 + 0.5 - x, row as f64 + 0.5 - z);
            dx * dx + dz * dz < reach * reach
        })
        .map(|cell| (cell, ground.way_to(cell, home)))
        .collect();
    cells.sort_by(|a, b| a.1.total_cmp(&b.1));
    cells
}

/// The stations of a map.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct Stops {
    pub list: Vec<Stop>,
    pub quarter: u64,
    /// By the rules of 1.06, a boot input: no price is held to where a cargo
    /// went, and a loss counts (#455).
    pub community: bool,
    /// Whether a price is held until the very quarter-day it is free again, a boot input. In
    /// games of before it was until the next time anybody asked for the freight after that
    /// day, so that a look at it could change the game.
    pub to_the_day: bool,
}

impl Stops {
    pub fn any_in(&self, cell: usize) -> bool {
        self.list.iter().any(|stop| stop.cell == cell)
    }

    fn find(&self, id: usize) -> Option<&Stop> {
        self.list.iter().find(|stop| stop.id == id)
    }

    /// The memories of the stations in a cell for each cargo of a plane that
    /// is on the map now.
    fn memories<'a>(
        &'a self,
        plane: &Plane,
        cell: usize,
    ) -> impl Iterator<Item = (usize, &'a Memory)> {
        let lanes = plane.cargo;
        let active = plane.rates.active;
        self.list
            .iter()
            .filter(move |stop| stop.cell == cell)
            .flat_map(move |stop| {
                bits(active).filter_map(move |lane| Some((lane, &stop.memory[lanes[lane]?])))
            })
    }

    /// The lanes nobody wants in the cell but a station there can send for
    /// more (`0x0042cbb0`).
    pub fn sold_on(&self, plane: &Plane, cell: usize) -> u8 {
        self.memories(plane, cell).fold(0, |sold, (lane, memory)| {
            let price = plane.shown(cell, lane);
            sold | u8::from(memory.draw > LEAST_DRAW && (price as f32) < memory.fetch) << lane
        })
    }

    /// Draws the cell's prices towards what the trains can fetch, the more
    /// the less there is to take (`0x0042cc50`).
    pub fn pull(&self, plane: &mut Plane, cell: usize) {
        for (lane, memory) in self.memories(plane, cell).collect::<Vec<_>>() {
            let price = plane.shown(cell, lane) as f32;
            let gap = memory.fetch - price;
            if memory.draw <= LEAST_DRAW || gap <= 0.0 {
                continue;
            }
            let supply = plane.stock[cell][lane] / (memory.draw / 2.0);
            if supply <= 3.0 {
                let part = (3.0 - f64::from(supply)) * 0.16666;
                let price = part * f64::from(gap) + f64::from(price);
                // What is read is written back: with an effect on prices the cell
                // keeps it twice over. A slip of the original, kept.
                let price = price as i32 / PRICE_UNIT;
                plane.price[cell][lane] = price.min(i32::from(MAX_PRICE)) as u16;
            }
        }
    }

    /// Holds the cell's prices to those where its cargoes last went
    /// (`0x0042cb30`, `0x0042c110`). 1.06 jumps over it (`0x0042cb3c`).
    pub fn hold(&self, plane: &mut Plane, cell: usize, quarter: u64) {
        let now = if self.to_the_day {
            quarter
        } else {
            self.quarter
        };
        if self.community {
            return;
        }
        for (lane, memory) in self.memories(plane, cell).collect::<Vec<_>>() {
            let Some((id, when)) = memory.sent else {
                continue;
            };
            let Some(stop) = self
                .find(id)
                .filter(|_| now as i64 - when < HELD_FOR as i64)
            else {
                continue;
            };
            let there = i32::from(plane.price[stop.cell][lane]) * PRICE_UNIT;
            let most = (there.max(LEAST_HELD) / PRICE_UNIT) as u16;
            plane.price[cell][lane] = plane.price[cell][lane].min(most);
        }
    }

    /// The memories fade at a month's end (`0x0047df70`).
    pub fn fade(&mut self) {
        for memory in self.list.iter_mut().flat_map(|stop| &mut stop.memory) {
            if memory.draw <= 0.0 {
                continue;
            }
            if self.quarter as i64 - memory.asked > REMEMBERED_FOR as i64 {
                memory.draw = 0.0;
                continue;
            }
            memory.draw = (f64::from(memory.draw) * (23.0 / 24.0)) as f32;
            memory.fetch = (f64::from(memory.fetch) * (119.0 / 120.0)) as f32;
        }
    }
}

/// What a station has of a cargo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Offer {
    pub cargo: usize,
    /// Loads in the cells it sells from.
    pub loads: f32,
    /// Dollars a load, at the station's own cell.
    pub price: i32,
}

/// Loads taken on at a station and what they are worth there.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Taken {
    pub loads: f32,
    pub worth: f32,
}

impl Freight {
    /// Plays by what 1.06 changed in the prices and the pay (#455), from the
    /// opening on: no train has run before it, so nothing was held yet.
    pub fn play_community(&mut self) {
        self.stops.community = true;
    }

    /// Holds prices to the day from the opening on ([`Stops::to_the_day`]).
    pub fn hold_to_the_day(&mut self) {
        self.stops.to_the_day = true;
    }

    /// Whether goods that lose on the way cost the company what they lose.
    pub fn pays_losses(&self) -> bool {
        self.stops.community
    }

    /// Puts up a small station at a place in terrain cells.
    pub fn open_stop(&mut self, id: usize, x: f64, z: f64) -> Result<(), FreightError> {
        self.open_stop_of(id, [x, z], SMALL)
    }

    /// [`Freight::open_stop`] of a size: 0 small, 1 medium, 2 large.
    pub fn open_stop_of(
        &mut self,
        id: usize,
        at: [f64; 2],
        size: usize,
    ) -> Result<(), FreightError> {
        let stop = Stop::new(&self.map.ground, self.map.cargo.len(), id, at, size.min(2))
            .filter(|_| self.stops.find(id).is_none())
            .ok_or_else(|| FreightError(format!("station {id} is off the map or not new")))?;
        self.stops.list.push(stop);
        self.open_ways();
        Ok(())
    }

    /// Gives a station the reach of another size. It remembers what it did.
    pub fn enlarge_stop(&mut self, id: usize, size: usize) {
        let ground = &self.map.ground;
        if let Some(stop) = self.stops.list.iter_mut().find(|stop| stop.id == id) {
            stop.size = size.min(2);
            stop.cells = reach(ground, stop.x, stop.z, stop.size);
        }
        self.survey_express();
    }

    pub fn close_stop(&mut self, id: usize) {
        if let Some(index) = self.stops.list.iter().position(|stop| stop.id == id) {
            self.stops.list.remove(index);
            self.close_ways(index);
        }
    }

    /// Around where and how far a station of a size at a place would sell from, and how many
    /// houses and other buildings are in the cells of it. All in terrain cells.
    pub fn reach_of(&self, at: [f64; 2], size: usize) -> ([f64; 2], f64, [usize; 2]) {
        let side = CELL_SIDE as f64;
        let cells = reach(&self.map.ground, at[0], at[1], size);
        let within = |placed: &super::Placed| {
            let cell = self.map.ground.cell_at(placed.x, placed.z);
            cell.is_some_and(|cell| cells.iter().any(|(one, _)| *one == cell))
        };
        let mut found = [0; 2];
        for (_, placed) in self.standing().filter(|(_, placed)| within(placed)) {
            found[usize::from(!self.is_house(placed))] += 1;
        }
        (
            middle(at, size).map(|at| at * side),
            REACH[size] * side,
            found,
        )
    }

    /// The cell a station stands in.
    pub fn stop_cell(&self, id: usize) -> Option<usize> {
        self.stops.find(id).map(|stop| stop.cell)
    }

    /// The cells a station sells from, nearest first.
    pub fn stop_cells(&self, id: usize) -> Vec<usize> {
        let stop = self.stops.find(id);
        stop.map_or_else(Vec::new, |stop| {
            stop.cells.iter().map(|&(cell, _)| cell).collect()
        })
    }

    /// Dollars a load of a cargo is worth at a station.
    pub fn stop_price(&self, id: usize, cargo: usize) -> Option<i32> {
        let stop = self.stops.find(id)?;
        Some(self.price(stop.cell, cargo))
    }

    /// What a station has and what each cargo on the map is worth there
    /// (`0x0047e240`), express left out.
    pub fn offers(&self, id: usize) -> Vec<Offer> {
        let Some(stop) = self.stops.find(id) else {
            return Vec::new();
        };
        (0..self.map.cargo.len())
            .filter(|&cargo| self.is_freight(cargo))
            .map(|cargo| {
                let (plane, lane) = self.place[cargo];
                let stock = &self.planes[plane].stock;
                Offer {
                    cargo,
                    loads: stop.cells.iter().map(|&(cell, _)| stock[cell][lane]).sum(),
                    price: self.price(stop.cell, cargo),
                }
            })
            .collect()
    }

    /// What a small station at a place in terrain cells would have of a cargo,
    /// and what a load is worth there. `None` off the map.
    pub fn would_offer(&self, x: f64, z: f64, cargo: usize) -> Option<Offer> {
        let ground = &self.map.ground;
        let cell = ground.cell_at(x, z)?;
        let (plane, lane) = self.place[cargo];
        let stock = &self.planes[plane].stock;
        let cells = reach(ground, x, z, SMALL);
        Some(Offer {
            cargo,
            loads: cells.iter().map(|&(cell, _)| stock[cell][lane]).sum(),
            price: self.price(cell, cargo),
        })
    }

    /// What a station of a size at a place in terrain cells would have of every cargo but
    /// passengers, mail and troops, as [`Self::offers`] gives it for one that stands there.
    pub fn would_offers(&self, x: f64, z: f64, size: usize) -> Vec<Offer> {
        let ground = &self.map.ground;
        let Some(stands) = ground.cell_at(x, z) else {
            return Vec::new();
        };
        let cells = reach(ground, x, z, size);
        let all = (0..self.map.cargo.len()).filter(|&cargo| self.is_freight(cargo));
        all.map(|cargo| {
            let (plane, lane) = self.place[cargo];
            let stock = &self.planes[plane].stock;
            Offer {
                cargo,
                loads: cells.iter().map(|&(cell, _)| stock[cell][lane]).sum(),
                price: self.price(stands, cargo),
            }
        })
        .collect()
    }

    /// The dry cells that hold most of a cargo, each away from those before it,
    /// for a map of where it is: their middles in terrain cells.
    pub fn richest(
        &self,
        cargo: usize,
        count: usize,
        wanted: &dyn Fn(f64, f64) -> bool,
    ) -> Vec<(f64, f64)> {
        /// Terrain cells between two of them: twice a station's reach.
        const APART: f64 = 2.5 * CELL_SIDE as f64;
        let ground = &self.map.ground;
        let (plane, lane) = self.place[cargo];
        let stock = &self.planes[plane].stock;
        let mut cells: Vec<usize> = (0..ground.cells())
            .filter(|&cell| stock[cell][lane] >= 0.05 && !ground.is_water(cell))
            .collect();
        cells.sort_by(|&a, &b| stock[b][lane].total_cmp(&stock[a][lane]).then(a.cmp(&b)));
        let mut found: Vec<(f64, f64)> = Vec::new();
        for (x, z) in cells.into_iter().map(|cell| ground.centre(cell)) {
            let apart = |at: &(f64, f64)| crate::exact::hypot(at.0 - x, at.1 - z) >= APART;
            if found.len() < count && found.iter().all(apart) && wanted(x, z) {
                found.push((x, z));
            }
        }
        found
    }

    /// Takes up to `most` loads of a cargo out of the cells of a station for
    /// one it is sent to, and lifts the prices in them to the station's less
    /// the way (`0x0047e9a0`).
    pub fn take(&mut self, id: usize, to: usize, cargo: usize, most: f32) -> Taken {
        let quarter = self.quarter;
        let (plane, lane) = self.place[cargo];
        let Some(stop) = self.stops.list.iter_mut().find(|stop| stop.id == id) else {
            return Taken::default();
        };
        let plane = &mut self.planes[plane];
        let price = plane.price[stop.cell][lane];
        let mut loads = 0.0f32;
        for &(cell, distance) in &stop.cells {
            let held = plane.stock[cell][lane];
            if held > 0.0 {
                let part = held.min(most - loads);
                plane.lift(cell, lane, price, distance);
                loads += part;
                plane.stock[cell][lane] = held - part;
                self.flow[cargo].used += f64::from(held) - f64::from(plane.stock[cell][lane]);
            }
        }
        let memory = &mut stop.memory[cargo];
        memory.asked = quarter as i64;
        if loads <= 0.0 {
            return Taken::default();
        }
        memory.sent = Some((to, quarter as i64));
        let price = plane.shown(stop.cell, lane);
        Taken {
            loads,
            worth: price as f32 * loads,
        }
    }

    /// Puts what a train brings into the cell of a station (`0x0041cbc0`).
    pub fn bring(&mut self, id: usize, cargo: usize, loads: f32) {
        if let Some(cell) = self.stops.find(id).map(|stop| stop.cell) {
            self.add_stock(cell, cargo, f64::from(loads));
        }
    }

    /// A train of up to `cars` cars is about to load at `id` for `to`: the
    /// station adds up what each could have carried there and for how much
    /// (`0x0047eb90`). Cars that find a full load leave the cargoes that would
    /// have paid better as wanted. Only what the train `admits`, a bit for each cargo,
    /// counts.
    pub fn reckon(&mut self, id: usize, to: usize, cars: usize, admits: u64) {
        let (Some(_), Some(there)) = (self.stops.find(id), self.stops.find(to)) else {
            return;
        };
        if id == to {
            return;
        }
        let there = there.cell;
        let mut offers = self.offers(id);
        offers.retain(|offer| admits >> offer.cargo & 1 != 0);
        let count = self.map.cargo.len();
        let mut given = vec![0.0f32; count];
        let mut asked = vec![0.0f32; count];
        let mut price = vec![0.0f32; count];
        for _ in 0..cars {
            let (mut best, mut most) = (None, 0.0f32);
            for offer in &offers {
                let left = offer.loads - given[offer.cargo];
                if left < LEAST_LOADS {
                    continue;
                }
                let gain = (self.price(there, offer.cargo) - offer.price) as f32 * left.min(1.0);
                if gain > most {
                    (best, most) = (Some(offer.cargo), gain);
                }
            }
            if let Some(cargo) = best {
                given[cargo] += 1.0;
            }
            for offer in &offers {
                let far = self.price(there, offer.cargo);
                if (far - offer.price) as f32 > most {
                    asked[offer.cargo] += 1.0;
                    price[offer.cargo] = far as f32;
                }
            }
        }
        let quarter = self.quarter;
        let stop = self.stops.list.iter_mut().find(|stop| stop.id == id);
        for (cargo, memory) in stop
            .into_iter()
            .flat_map(|stop| &mut stop.memory)
            .enumerate()
        {
            if !heard(&given, &asked, cargo) {
                continue;
            }
            memory.asked = quarter as i64;
            memory.note(asked[cargo], price[cargo]);
        }
    }
}

/// Whether the station takes note of a cargo.
///
/// **A slip of the original, kept.** The loop at `0x0047eeb0` counts the cargoes
/// from 0 and the arrays from 1: it asks whether anything happened to the
/// cargo before, and then notes this one.
fn heard(given: &[f32], asked: &[f32], cargo: usize) -> bool {
    cargo
        .checked_sub(1)
        .is_some_and(|before| given[before] > 0.0 || asked[before] > 0.0)
}

impl Freight {
    /// Gives a station what it remembers of a cargo as a game is taken over: the loads and
    /// their price, the quarter-days since a train asked, and the station one was last sent to
    /// with those since.
    pub(crate) fn remember(
        &mut self,
        (id, cargo): (usize, usize),
        (draw, fetch): (f32, f32),
        asked: i64,
        sent: Option<(usize, i64)>,
    ) {
        let now = self.quarter as i64;
        let stop = self.stops.list.iter_mut().find(|stop| stop.id == id);
        if let Some(memory) = stop.and_then(|stop| stop.memory.get_mut(cargo)) {
            *memory = Memory {
                draw,
                fetch,
                asked: now - asked,
                sent: sent.map(|(to, since)| (to, now - since)),
            };
        }
    }

    /// What a station remembers of a cargo: the loads its trains could have
    /// taken and what a load could have fetched.
    pub fn drawn(&self, id: usize, cargo: usize) -> Option<(f32, f32)> {
        let memory = self.stops.find(id)?.memory.get(cargo)?;
        Some((memory.draw, memory.fetch))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::freight::cells::Rates;

    #[test]
    fn a_station_notes_the_cargo_after_the_one_something_happened_to() {
        let (given, asked) = ([1.0, 0.0, 0.0, 0.0], [0.0, 0.0, 2.0, 0.0]);
        let noted: Vec<bool> = (0..4).map(|cargo| heard(&given, &asked, cargo)).collect();
        assert_eq!(noted, [false, true, false, true]);
    }

    /// The first train of a saved game of the original had just loaded for a
    /// place that paid $180,000 and $61,904 for what it could not take: the
    /// station held one load of each at $135,000 and $46,428.
    #[test]
    fn a_first_note_is_three_quarters_of_the_price_as_a_save_has_it() {
        for (price, held) in [(180_000.0, 135_000.0), (61_904.0, 46_428.0)] {
            let mut memory = Memory::default();
            memory.note(1.0, price);
            assert_eq!((memory.draw, memory.fetch), (1.0, held));
        }
    }

    /// The same game's stations, one medium and one large, held 9 and 25 cells.
    #[test]
    fn stations_reach_as_far_as_a_save_says() {
        let land = crate::freight::Land {
            cols: 40,
            rows: 40,
            heights: vec![1.0; 1600],
            classes: vec![0; 1600],
        };
        let ground = Ground::new(&land).expect("ground");
        let cells = |size| reach(&ground, 5.04 * 4.0, 5.38 * 4.0, size).len();
        assert_eq!([0, 1, 2].map(cells), [4, 9, 25]);
    }

    /// A cell with a station that remembers one cargo.
    fn station(price: u16, stock: f32, memory: Memory) -> (Stops, Plane) {
        let mut plane = Plane {
            cargo: [Some(0), None, None, None, None, None, None, None],
            price: vec![[0; 8]; 2],
            demand: vec![[0; 8]; 2],
            stock: vec![[0.0; 8]; 2],
            wasted: [0.0; 8],
            makes: vec![0; 2],
            takes: vec![0; 2],
            rates: Rates::new(0, 2, false, [Some((30_000.0, 0.1)); 8]),
        };
        (plane.price[0][0], plane.stock[0][0]) = (price, stock);
        let stop = |id: usize, memory| Stop {
            id,
            x: 0.0,
            z: 0.0,
            cell: id,
            size: SMALL,
            cells: Vec::new(),
            memory: vec![memory],
        };
        let stops = Stops {
            list: vec![stop(0, memory), stop(1, Memory::default())],
            quarter: 100,
            community: false,
            to_the_day: false,
        };
        (stops, plane)
    }

    #[test]
    fn a_price_moves_toward_what_the_trains_can_fetch() {
        let memory = Memory {
            draw: 2.0,
            fetch: 64_000.0,
            ..Memory::default()
        };
        let pulled = |stock| {
            let (stops, mut plane) = station(2_000, stock, memory);
            assert_eq!(stops.sold_on(&plane, 0), 1, "it can be sold for more");
            stops.pull(&mut plane, 0);
            i32::from(plane.price[0][0]) * PRICE_UNIT
        };
        // From $32,000 by half of the gap with nothing there, by a third with
        // half of what is asked for, by nothing with one and a half times that.
        assert!((pulled(0.0) - 48_000).abs() <= 16);
        assert!((pulled(1.0) - 42_666).abs() <= 16);
        assert_eq!((pulled(3.0), pulled(3.1)), (32_000, 32_000));
        let (stops, mut plane) = station(5_000, 0.0, memory);
        assert_eq!(stops.sold_on(&plane, 0), 0, "it is dearer here");
        stops.pull(&mut plane, 0);
        assert_eq!(plane.price[0][0], 5_000);
    }

    #[test]
    fn a_price_is_held_to_where_the_goods_went_for_two_years() {
        let held = |there: u16, since: u64| {
            let memory = Memory {
                sent: Some((1, 100)),
                ..Memory::default()
            };
            let (mut stops, mut plane) = station(2_000, 0.0, memory);
            stops.quarter = 100 + since;
            plane.price[1][0] = there;
            stops.hold(&mut plane, 0, stops.quarter);
            plane.price[0][0]
        };
        assert_eq!((held(1_500, 0), held(2_500, 0)), (1_500, 2_000));
        assert_eq!(held(10, 0), 250, "not under $4,000");
        assert_eq!(
            (held(1_500, HELD_FOR - 1), held(1_500, HELD_FOR)),
            (1_500, 2_000)
        );
    }

    #[test]
    fn a_price_is_free_on_the_day_and_not_when_somebody_looks() {
        // Two years are over within a stretch of the sweep that began before.
        let held = |to_the_day: bool, began: u64, now: u64| {
            let memory = Memory {
                sent: Some((1, 100)),
                ..Memory::default()
            };
            let (mut stops, mut plane) = station(2_000, 0.0, memory);
            stops.quarter = 100 + began;
            stops.to_the_day = to_the_day;
            plane.price[1][0] = 1_500;
            stops.hold(&mut plane, 0, 100 + now);
            plane.price[0][0]
        };
        for began in [HELD_FOR - 9, HELD_FOR - 1, HELD_FOR] {
            assert_eq!(held(true, began, HELD_FOR), 2_000);
        }
        assert_eq!(held(true, HELD_FOR - 9, HELD_FOR - 1), 1_500);
        // The first rules of freight, which kept games go by.
        assert_eq!(held(false, HELD_FOR - 9, HELD_FOR), 1_500);
        assert_eq!(held(false, HELD_FOR, HELD_FOR), 2_000);
    }

    /// The boundary of rule A in `docs/evidence/rules-106-v1.md`: $20,000 here, and
    /// $10,000, $20,000 and $24,000 where the cargo went.
    #[test]
    fn by_the_rules_of_1_06_no_price_is_held() {
        let price = |there: u16, community: bool| {
            let memory = Memory {
                sent: Some((1, 100)),
                ..Memory::default()
            };
            let (mut stops, mut plane) = station(1_250, 0.0, memory);
            stops.community = community;
            plane.price[1][0] = there;
            stops.hold(&mut plane, 0, stops.quarter);
            i32::from(plane.price[0][0]) * PRICE_UNIT
        };
        assert_eq!((price(625, false), price(625, true)), (10_000, 20_000));
        for there in [1_250, 1_500] {
            assert_eq!((price(there, false), price(there, true)), (20_000, 20_000));
        }
    }

    #[test]
    fn what_a_station_remembers_fades_and_is_forgotten_after_four_years() {
        let ore = Memory {
            draw: 2.0,
            fetch: 60_000.0,
            asked: 0,
            sent: None,
        };
        let stop = Stop {
            id: 1,
            x: 0.0,
            z: 0.0,
            cell: 0,
            size: SMALL,
            cells: Vec::new(),
            memory: vec![ore],
        };
        let mut stops = Stops {
            list: vec![stop],
            quarter: QUARTERS_A_MONTH,
            community: false,
            to_the_day: false,
        };
        stops.fade();
        let memory = stops.list[0].memory[0];
        assert!((memory.draw - 2.0 * 23.0 / 24.0).abs() < 1e-6);
        assert!((memory.fetch - 59_500.0).abs() < 0.1);
        stops.quarter = 48 * QUARTERS_A_MONTH;
        stops.fade();
        assert!(stops.list[0].memory[0].draw > 0.0);
        stops.quarter += QUARTERS_A_MONTH;
        stops.fade();
        assert_eq!(stops.list[0].memory[0].draw, 0.0);
    }
}
