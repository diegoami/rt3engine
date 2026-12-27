//! The map of a cargo: its price and what lies of it in every cell, and the scale by which
//! the original colours the prices (`0x00450160`, `docs/evidence/cargo-map-v1.md`).

use super::cells::{bits, Plane};
use super::ground::CELL_SIDE;
use super::Freight;

/// How far under the lowest price of a place that makes the cargo the scale may begin, by
/// the mean price: the first of these that is over the mean, else [`WIDEST`].
const MARGINS: [(f32, f32); 5] = [
    (50_000.0, 15_000.0),
    (80_000.0, 20_000.0),
    (110_000.0, 25_000.0),
    (150_000.0, 30_000.0),
    (200_000.0, 35_000.0),
];
const WIDEST: f32 = 40_000.0;
/// Prices that lie closer together than this are shown over so much, about their middle.
const LEAST_SPAN: f32 = 125_000.0;

/// What a map of a cargo shows, cell by cell, the south row first.
#[derive(Debug, Clone, PartialEq)]
pub struct Overview {
    pub rows: usize,
    pub cols: usize,
    /// How many terrain cells a cell is wide.
    pub side: usize,
    /// Dollars for a load. Empty for passengers, mail and troops, and for all cargoes.
    pub prices: Vec<i32>,
    /// The loads that lie there.
    pub loads: Vec<f32>,
    pub water: Vec<bool>,
    /// The lowest price of the scale and how far it reaches.
    pub scale: (f32, f32),
    /// The dry cell where a load is worth most, the first of them.
    pub dearest: Option<usize>,
    /// The cells with an industry that makes it, and with one that takes it in.
    pub makes: Vec<usize>,
    pub takes: Vec<usize>,
}

impl Overview {
    /// Where a price lies on the scale: 0 for the lowest and 1 for the highest.
    pub fn share(&self, cell: usize) -> Option<f32> {
        let price = *self.prices.get(cell)? as f32;
        let (low, span) = self.scale;
        Some(((price - low) / span).clamp(0.0, 1.0))
    }

    /// The cell over a place given in terrain cells.
    pub fn cell_at(&self, x: f64, z: f64) -> Option<usize> {
        let side = self.side as f64;
        let inside = |at: f64, count: usize| at >= 0.0 && at < side * count as f64;
        (inside(x, self.cols) && inside(z, self.rows))
            .then(|| (z / side) as usize * self.cols + (x / side) as usize)
    }

    /// The middle of a cell in terrain cells.
    pub fn centre(&self, cell: usize) -> (f64, f64) {
        let middle = |at: usize| (at as f64 + 0.5) * self.side as f64;
        (middle(cell % self.cols), middle(cell / self.cols))
    }
}

/// The scale of some prices, each with whether the cargo is made there.
fn scale(prices: impl Iterator<Item = (f32, bool)>) -> (f32, f32) {
    let (mut low, mut high, mut made) = (f32::INFINITY, f32::NEG_INFINITY, f32::INFINITY);
    let (mut sum, mut count) = (0.0_f64, 0.0_f64);
    for (price, makes) in prices {
        (low, high) = (low.min(price), high.max(price));
        if makes {
            made = made.min(price);
        }
        (sum, count) = (sum + f64::from(price), count + 1.0);
    }
    if count == 0.0 {
        return (0.0, 1.0);
    }
    let mean = (sum / count) as f32;
    let margin = MARGINS.iter().find(|(under, _)| mean < *under);
    let margin = margin.map_or(WIDEST, |(_, margin)| *margin);
    // What is far cheaper than any place that makes it, over mountains, is off the scale.
    let floor = made - margin;
    if made.is_finite() && low < floor && low < mean - 0.75 * margin {
        low = floor;
    }
    if high - low < LEAST_SPAN {
        low = ((high + low) / 2.0 - LEAST_SPAN / 2.0).max(0.0);
        high = low + LEAST_SPAN;
    }
    (low, (high - low).max(1.0))
}

impl Freight {
    /// The map of a cargo, or of all that lies anywhere.
    pub fn overview(&self, cargo: Option<usize>) -> Overview {
        let ground = &self.map.ground;
        let cells = 0..ground.cells();
        let water: Vec<bool> = cells.clone().map(|cell| ground.is_water(cell)).collect();
        let lies = |cell: usize| match cargo {
            Some(cargo) => self.stock(cell, cargo) as f32,
            None => (0..self.map.cargo.len())
                .map(|cargo| self.stock(cell, cargo) as f32)
                .sum(),
        };
        let priced = cargo.filter(|cargo| !self.map.cargo[*cargo].express);
        let prices: Vec<i32> = priced.map_or_else(Vec::new, |cargo| {
            cells.clone().map(|cell| self.price(cell, cargo)).collect()
        });
        let dry = |cell: &usize| !water[*cell];
        let with = |set: fn(&Plane) -> &Vec<u8>| -> Vec<usize> {
            let Some((plane, lane)) = priced.map(|cargo| self.place[cargo]) else {
                return Vec::new();
            };
            let there = |cell: &usize| bits(set(&self.planes[plane])[*cell]).any(|one| one == lane);
            cells.clone().filter(there).collect()
        };
        let makes = with(|plane| &plane.makes);
        let takes = with(|plane| &plane.takes);
        let scale = priced.map_or((0.0, 1.0), |_| {
            let made = |cell: usize| makes.binary_search(&cell).is_ok();
            let dry = cells.clone().filter(dry);
            scale(dry.map(|cell| (prices[cell] as f32, made(cell))))
        });
        let dearest = priced.and_then(|_| {
            let dry = cells.clone().filter(dry);
            dry.max_by_key(|cell| (prices[*cell], std::cmp::Reverse(*cell)))
        });
        Overview {
            rows: ground.rows,
            cols: ground.cols,
            side: CELL_SIDE,
            loads: cells.map(lies).collect(),
            prices,
            water,
            scale,
            dearest,
            makes,
            takes,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scale_reaches_from_the_lowest_price_to_the_highest() {
        let of = |prices: &[(f32, bool)]| scale(prices.iter().copied());
        assert_eq!(of(&[]), (0.0, 1.0));
        assert_eq!(
            of(&[(10_000.0, true), (300_000.0, false)]),
            (10_000.0, 290_000.0)
        );
        // Prices that lie close together are not blown up.
        assert_eq!(
            of(&[(180_000.0, true), (200_000.0, false)]),
            (127_500.0, 125_000.0)
        );
        assert_eq!(of(&[(20_000.0, true)]), (0.0, 125_000.0));
        // One place that nobody comes to is off the scale: the mean is $225,000.
        let (low, span) = of(&[
            (0.0, false),
            (200_000.0, true),
            (300_000.0, false),
            (400_000.0, false),
        ]);
        assert_eq!((low, span), (160_000.0, 240_000.0));
    }
}
