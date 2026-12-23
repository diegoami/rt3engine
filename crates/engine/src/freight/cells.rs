//! What a cell does twice a month: waste, prices and passing goods on.

use super::ground::WATER;
use super::{Freight, DEMAND_UNIT, PRICE_UNIT};

/// Updates of a cell in a year.
const UPDATES: f64 = 24.0;
/// How much faster prices move in the warm-up.
const WARM_UP_SPEED: f64 = 3.0;
/// The factor on the base price by the state of the economy (`0x005f33a4`).
const ECONOMY_PRICE: [f64; 5] = [0.9, 0.95, 1.0, 1.05, 1.1];
const MAX_STORED: i32 = 65_000;
/// Part of the stock that goes to the best neighbour.
const MOVED: f64 = 0.22;
/// Draws above this let a cell look over any edge.
const NO_LIMIT_ABOVE: i32 = 27_000;

/// Truncates like the original's rounding helper (`0x005a10d0`).
fn whole(value: f64) -> i32 {
    value as i32
}

/// How much of a cargo spoils in a year, over its factor: more from the sixth
/// year of a game to the twenty-first.
fn waste_rate(years: i32) -> f64 {
    if years < 5 {
        0.3
    } else {
        f64::from(years.min(20) - 5) * 0.02 + 0.3
    }
}

/// The multiples of the current base price a price is held between
/// (`0x0041ede0`).
fn price_limits(base: f32) -> (f64, f64) {
    match base {
        b if b < 50_000.0 => (0.1, 2.2),
        b if b < 125_000.0 => (0.2, 2.0),
        b if b < 190_000.0 => (0.4, 1.8),
        _ => (0.5, 1.6),
    }
}

/// The yearly pull on a price where the cargo is wanted, by the stock over
/// the demand.
///
/// **A slip of the original, kept.** The last three slopes run backwards: at
/// 4.05 the pull jumps from 0 to −0.16 and climbs back towards −0.04 at 6.75.
fn wanted_pull(supply: f64) -> f64 {
    let slope = |end: f64, over: f64| (end - supply) / over;
    if supply < 0.01 {
        0.25
    } else if supply < 1.35 {
        slope(1.35, 1.35) * 0.17 + 0.09
    } else if supply < 2.7 {
        slope(2.7, 1.35) * 0.09
    } else if supply < 4.05 {
        slope(4.05, 1.35) * -0.04
    } else if supply < 6.75 {
        -0.04 - slope(6.75, 2.7) * 0.12
    } else if supply < 10.8 {
        -0.16 - slope(10.8, 4.05) * 0.24
    } else {
        -0.4
    }
}

/// The dearest an edge a far look may cross, in the warm-up.
///
/// **A slip of the original, kept.** It means to read the distance of the
/// first step, but walks past the eight distances into the stocks that follow
/// them in the cell: the two halves of each stock's f32. The original counts
/// cargoes from 1, so the first two looks find nothing and the other six what
/// the cell holds of the first three cargoes.
fn far_look_distance(stock: &[f32], look: usize) -> i32 {
    let bits = (look / 2)
        .checked_sub(1)
        .and_then(|cargo| stock.get(cargo))
        .map_or(0, |stock| stock.to_bits());
    (bits >> (16 * (look % 2)) & 0xffff) as i32
}

impl Freight {
    /// `0x0042ce00`.
    pub(super) fn waste_and_price(&mut self, cell: usize) {
        let warm = self.warming_up();
        let speed = if warm { WARM_UP_SPEED } else { 1.0 } / UPDATES;
        let rate = waste_rate(self.year() - self.map.start_year);
        for cargo in 0..self.map.cargo.len() {
            if !self.is_freight(cargo) {
                continue;
            }
            let at = self.at(cell, cargo);
            let kind = &self.map.cargo[cargo];
            let (base, factor) = (kind.price, f64::from(kind.factor));
            if self.stock[at] != 0.0 {
                let before = self.stock[at];
                self.stock[at] = keep(before, rate * factor / UPDATES);
                self.flow[cargo].wasted += f64::from(before) - f64::from(self.stock[at]);
            }
            let stock = f64::from(self.stock[at]);
            if self.demand[at] == 0 {
                let full = stock.min(5.0) / 5.0;
                let fall = if self.makes[cell] >> cargo & 1 == 1 {
                    -0.35 - full * 0.2
                } else {
                    -0.2 - full * 0.3
                };
                let price = f64::from(self.price[at]);
                self.price[at] = whole((fall * speed + 1.0) * price) as u16;
                continue;
            }
            let wanted = f64::from(self.demand[at]) / DEMAND_UNIT;
            let supply = stock / wanted;
            let mut pull = wanted_pull(supply);
            if pull > 0.0 && self.takes[cell] >> cargo & 1 == 1 {
                pull *= 1.8;
                if wanted >= 2.5 {
                    pull *= 1.6;
                }
            }
            let old = i32::from(self.price[at]) * PRICE_UNIT;
            let par = ECONOMY_PRICE[self.map.economy] * f64::from(base);
            let dearness = f64::from(old) / par;
            if dearness < 1.0 && pull > 0.0 {
                pull *= (1.0 - dearness) * 1.5 + 1.0;
            }
            if dearness > 1.0 && pull < 0.0 {
                pull *= (dearness + 0.5) / 1.5;
            }
            if pull > 0.0 && supply > 0.001 {
                pull *= 0.8;
            }
            let mut price = whole((pull * speed + 1.0) * f64::from(old));
            let (lowest, highest) = price_limits(base);
            if f64::from(price) < par * lowest {
                price = whole(par * lowest);
            } else if f64::from(price) > par * highest {
                // A price over the highest eases down, or creeps up to $10,000
                // over it while there is nothing to be had.
                let cap = whole(par * highest);
                let eased = if supply < 0.001 {
                    old + 1000
                } else {
                    old - 3000
                };
                price = price.min(eased.clamp(cap, cap + 10_000));
            }
            self.price[at] = (price / PRICE_UNIT).min(MAX_STORED) as u16;
            self.demand[at] = self.fade(self.demand[at]);
        }
    }

    /// Lets a demand fade by 1/24. A small one goes in steps of two, by
    /// chance.
    fn fade(&mut self, demand: u16) -> u16 {
        if demand > 48 {
            whole(f64::from(demand) * f64::from(0.958_333_3_f32)) as u16
        } else if self.rng.between(0, 24) <= i32::from(demand / 2) {
            demand.saturating_sub(2)
        } else {
            demand
        }
    }

    /// Looks for the neighbour that pays best and sends goods there
    /// (`0x0042c1b0`).
    pub(super) fn spread(&mut self, cell: usize) {
        let warm = self.warming_up();
        let limit = match self.rng.between(1000, 30_000) {
            draw if draw > NO_LIMIT_ABOVE => i32::MAX,
            draw => draw,
        };
        let mut looks = [(0usize, 0i32); 16];
        let mut open = 0;
        for look in 0..if warm { 16 } else { 8 } {
            let (way, far) = (look % 8, look >= 8);
            let Some(next) = self
                .map
                .ground
                .neighbour(cell, way, if far { 4 } else { 1 })
            else {
                continue;
            };
            let edges = &self.map.ground.edges;
            let gate = if far {
                far_look_distance(
                    &self.stock[self.at(cell, 0)..self.at(cell + 1, 0)],
                    look - 8,
                )
            } else {
                i32::from(edges[cell][way])
            };
            let shore = (self.map.ground.flags[cell] ^ self.map.ground.flags[next]) & WATER != 0;
            if gate > limit || shore && (far || !(self.port[cell] || self.port[next])) {
                continue;
            }
            let distance = if far {
                (0..4)
                    .filter_map(|step| self.map.ground.neighbour(cell, way, step))
                    .map(|on_the_way| i32::from(edges[on_the_way][way]))
                    .sum()
            } else {
                gate
            };
            looks[open] = (next, distance);
            open += 1;
        }
        for cargo in 0..self.map.cargo.len() {
            if !self.is_freight(cargo) {
                continue;
            }
            let own = i32::from(self.price[self.at(cell, cargo)]);
            // Dollars for a unit of distance, in 1/256.
            let heavy = f64::from(self.map.cargo[cargo].factor) / 8064.0 * 1.6 / 0.00016 + 1.0;
            let toll = whole((heavy * f64::from(own) * 0.00016 + 2.2) * 256.0);
            let mut best = (0, 0, 0);
            for &(next, distance) in &looks[..open] {
                // The shift by 12 also turns dollars into price units.
                let loss = distance.wrapping_mul(toll) >> 12;
                let gain = i32::from(self.price[self.at(next, cargo)]) - loss - own;
                if gain > best.0 {
                    best = (gain, next, loss);
                }
            }
            if best.0 > 0 {
                self.send(cell, best.1, cargo, best.2);
            }
        }
    }

    /// `0x0042bf80`.
    fn send(&mut self, from: usize, to: usize, cargo: usize, loss: i32) {
        let (here, there) = (self.at(from, cargo), self.at(to, cargo));
        let stock = f64::from(self.stock[here]);
        let mut moved = stock * MOVED;
        if self.makes[from] >> cargo & 1 == 1 && stock - moved < 0.601 {
            moved *= 0.25;
        }
        if stock < f64::from(self.demand[here]) / DEMAND_UNIT {
            moved *= 0.4;
        }
        let moved = moved as f32;
        self.stock[here] -= moved;
        self.stock[there] += moved;
        self.price[here] = (i32::from(self.price[there]) - loss).max(0) as u16;
    }
}

/// A stock after its waste. What lies above 3 and 6 loads wastes again.
fn keep(stock: f32, waste: f64) -> f32 {
    if f64::from(stock) <= 0.0005 {
        return 0.0;
    }
    let once = |stock: f32| ((1.0 - waste) * f64::from(stock)) as f32;
    let mut left = once(stock);
    if left > 3.0 {
        left = once(left);
        if left > 6.0 {
            left = once(left);
        }
    }
    left
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pull_on_a_price_keeps_the_originals_jumps() {
        let near = |supply: f64, pull: f64| (wanted_pull(supply) - pull).abs() < 1e-9;
        assert!(near(0.0, 0.25) && near(0.5 * 1.35, 0.175));
        assert!(near(1.35, 0.09) && near(2.7, -0.04) && near(20.0, -0.4));
        // Up from nothing to a steep fall, and back.
        assert!(wanted_pull(4.049) > -0.001);
        assert!(near(4.05, -0.16));
        assert!(wanted_pull(6.749) > -0.041);
        assert!(near(6.75, -0.4));
    }

    #[test]
    fn a_far_look_reads_stocks_for_distances() {
        // 2.5 is 0x40200000.
        let stock = [2.5, 0.0, 1.0];
        let looks: Vec<i32> = (0..8).map(|look| far_look_distance(&stock, look)).collect();
        assert_eq!(looks, [0, 0, 0, 0x4020, 0, 0, 0, 0x3f80]);
        assert_eq!(far_look_distance(&[], 7), 0);
    }

    #[test]
    fn stock_wastes_once_for_each_three_loads_up_to_nine() {
        assert_eq!(keep(0.0004, 0.1), 0.0);
        assert_eq!(keep(2.0, 0.5), 1.0);
        assert_eq!(keep(8.0, 0.5), 2.0);
        assert_eq!(keep(32.0, 0.5), 4.0);
        let near = |years: i32, rate: f64| (waste_rate(years) - rate).abs() < 1e-9;
        assert!(near(-3, 0.3) && near(5, 0.3) && near(20, 0.6) && near(90, 0.6));
    }
}
