//! The map of a cargo (#684, `docs/evidence/cargo-map-v1.md`): what a load is worth in
//! every cell, by colour, where it is dearest and where loads lie, and both in numbers under
//! the pointer. It is worked out once a month and for each cargo, and changes nothing.

use engine::freight::Overview;
use raster2d::{Frame, Rgb};
use rt3_kit::typed::plain_name;

use super::*;
use crate::overlay;

/// The ground where there is no price: under all cargoes, people and mail.
const NO_PRICE: Rgb = [214, 190, 180];
/// What is said of passengers, mail and troops, which have no price.
const FARES: &str = "What they pay hangs on how far they go and how fast. Who waits is told at a \
                     station, once a railway leads on from it.";
/// The least of a cargo that has a box, in loads, as the train lists it at a station.
const LEAST: f32 = 0.05;
/// The most boxes one over the other in a cell.
const MOST_BOXES: usize = 6;
/// The marks over an industry that makes the cargo, and one that takes it in, as the
/// original has them (`RT3.lng` 3826).
const MAKES: Rgb = [236, 32, 32];
const TAKES: Rgb = [40, 214, 60];

/// The map as it was worked out, and what for.
pub(super) struct CargoMap {
    /// The cargo's name; `None` for all of them.
    cargo: Option<String>,
    month: u32,
    /// Counts the maps, so that the ground is drawn anew for each.
    turn: u64,
    overview: Overview,
    tints: Vec<Rgb>,
}

/// The original's colour of a price by its place on the scale (`0x0051dfc0`): red for the
/// lowest, yellow in the middle and green for the highest.
pub(super) fn colour(share: f32) -> Rgb {
    let part = |at: f32| -> f32 {
        if at < 0.333 {
            0.6 + 0.4 * at / 0.333
        } else if at < 0.5 {
            1.0
        } else if at < 0.867 {
            1.0 - (at - 0.5) / 0.367
        } else {
            0.0
        }
    };
    let share = share.clamp(0.0, 1.0);
    [
        (part(share) * 255.0) as u8,
        (part(1.0 - share) * 255.0) as u8,
        0,
    ]
}

impl SessionHost {
    /// The cargoes the map trades, by their names, in the order of the alphabet.
    pub(super) fn cargo_names(&self) -> Vec<String> {
        let Some(freight) = self.session.freight() else {
            return Vec::new();
        };
        let all = freight.map().cargo.iter().enumerate();
        let traded = all.filter(|(index, _)| freight.is_traded(*index));
        let mut names: Vec<String> = traded.map(|(_, one)| one.name.clone()).collect();
        names.sort_by(|a, b| plain_name(a).cmp(plain_name(b)));
        names
    }

    /// Tells the host which cargo's map is open: `None` for no map, and `Some(None)` for that
    /// of all cargoes.
    pub fn read_cargo_map(&mut self, open: Option<Option<&str>>) {
        let Some(cargo) = open else {
            self.cargo_map = None;
            return;
        };
        let month = self.session.month();
        let there = self.cargo_map.as_ref();
        if there.is_some_and(|map| map.cargo.as_deref() == cargo && map.month == month) {
            return;
        }
        let Some(overview) = self.session.cargo_map(cargo) else {
            self.cargo_map = None;
            return;
        };
        let tints = self.tints_of(&overview);
        self.cargo_maps += 1;
        self.cargo_map = Some(CargoMap {
            cargo: cargo.map(str::to_string),
            month,
            turn: self.cargo_maps,
            overview,
            tints,
        });
    }

    /// The colour of every cell of the terrain.
    fn tints_of(&self, overview: &Overview) -> Vec<Rgb> {
        let Some(terrain) = &self.terrain else {
            return Vec::new();
        };
        let coloured: Vec<Rgb> = (0..overview.rows * overview.cols)
            .map(|cell| overview.share(cell).map_or(NO_PRICE, colour))
            .collect();
        let cells = (0..terrain.rows).flat_map(|row| (0..terrain.cols).map(move |col| (row, col)));
        cells
            .map(|(row, col)| {
                let (row, col) = (row / overview.side, col / overview.side);
                let inside = row < overview.rows && col < overview.cols;
                let cell = inside.then(|| coloured[row * overview.cols + col]);
                cell.unwrap_or(NO_PRICE)
            })
            .collect()
    }

    pub(super) fn cargo_tints(&self) -> Vec<Rgb> {
        let map = self.cargo_map.as_ref();
        map.map_or_else(Vec::new, |map| map.tints.clone())
    }

    /// Which map the ground is coloured by; 0 for none.
    pub(super) fn cargo_turn(&self) -> u64 {
        self.cargo_map.as_ref().map_or(0, |map| map.turn)
    }

    /// Draws the boxes where loads lie, and the marks of who makes the cargo and who takes it.
    pub(super) fn draw_cargo_map(&self, frame: &mut Frame) {
        let Some(CargoMap { overview, .. }) = &self.cargo_map else {
            return;
        };
        let world = |cell: usize| {
            let (x, z) = overview.centre(cell);
            [x, z].map(|at| at * engine::track::TERRAIN_CELL_UNITS)
        };
        let (w, h) = (f64::from(self.width), f64::from(self.height));
        for (cell, loads) in overview.loads.iter().enumerate() {
            if *loads < LEAST {
                continue;
            }
            let Some((x, y)) = self.screen(world(cell)) else {
                continue;
            };
            if !(0.0..w).contains(&x) || !(0.0..h).contains(&y) {
                continue;
            }
            // A box for each load that was begun, one over the other, the last as wide as
            // it is full.
            let count = (loads.ceil() as usize).clamp(1, MOST_BOXES);
            for nth in 0..count {
                let full = (loads - nth as f32).clamp(0.2, 1.0);
                overlay::box_of(frame, (x, y - 4.0 * nth as f64), full);
            }
        }
        for (cells, colour) in [(&overview.takes, TAKES), (&overview.makes, MAKES)] {
            for at in cells.iter().filter_map(|cell| self.screen(world(*cell))) {
                overlay::peak(frame, at, colour);
            }
        }
    }

    /// What the map says while the pointer is off it: how it is read, and where a load is
    /// worth most.
    fn about_the_map(&self, map: &CargoMap) -> String {
        if map.cargo.is_none() {
            return "Boxes are loads that lie there. Click a cargo for what it is worth."
                .to_string();
        }
        let overview = &map.overview;
        let Some(cell) = overview.dearest else {
            return FARES.to_string();
        };
        // Where goods have no price none is dearest.
        if overview.prices[cell] <= 0 {
            return "Red marks make it, green ones take it. Boxes are loads.".to_string();
        }
        let (x, z) = overview.centre(cell);
        let at = [x, z].map(|part| part * engine::track::TERRAIN_CELL_UNITS);
        let away = |place: &&Place| engine::track::distance(place.at, at);
        let places = self.session.places().iter();
        let near = places.min_by(|a, b| away(a).total_cmp(&away(b)));
        let near = near.map_or(String::new(), |place| format!(" near {}", place.name));
        format!(
            "Worth most{near}: {} a load. Red marks make it, green ones take it. Boxes are loads.",
            money(f64::from(overview.prices[cell]))
        )
    }

    /// What the map says of the place under the pointer: the cargo, and its numbers.
    pub(super) fn cargo_here(&self) -> Option<(String, String)> {
        let map = self.cargo_map.as_ref()?;
        let name = match &map.cargo {
            Some(cargo) => plain_name(cargo).to_string(),
            None => "All cargo".to_string(),
        };
        let told = |words: String| Some((name.clone(), words));
        let Some(at) = self.pointer else {
            return told(self.about_the_map(map));
        };
        let place = at.map(|part| part / engine::track::TERRAIN_CELL_UNITS);
        let cell = map.overview.cell_at(place[0], place[1])?;
        let Some(cargo) = &map.cargo else {
            return told(format!("{:.1} loads lie here.", map.overview.loads[cell]));
        };
        if map.overview.prices.is_empty() {
            return told(FARES.to_string());
        }
        // Both as they are now, by the station's own reckoning.
        let offer = self.session.goods_at(at, cargo)?;
        let freight = self.session.freight()?;
        let index = freight
            .map()
            .cargo
            .iter()
            .position(|one| one.name == *cargo)?;
        let lies = freight.stock(cell, index);
        told(format!(
            "{} a load. {lies:.1} loads lie here, and a small station would have {:.1}.",
            money(f64::from(offer.price)),
            offer.loads
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_price_is_red_at_the_low_end_and_green_at_the_high_one() {
        assert_eq!(colour(0.0), [153, 0, 0]);
        assert_eq!(colour(0.5), [255, 255, 0]);
        assert_eq!(colour(1.0), [0, 153, 0]);
        // Orange between, and yellow-green after.
        let [red, green, _] = colour(0.34);
        assert!(red == 255 && (100..180).contains(&green), "{green}");
        let [red, green, _] = colour(0.66);
        assert!(green == 255 && (100..180).contains(&red), "{red}");
    }
}
