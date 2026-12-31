//! What a cell does twice a month: waste, prices and passing goods on.
//!
//! The rules work on each cargo by itself, so the arrays are cut into
//! [`Plane`]s of eight cargoes that know nothing of each other. A plane goes
//! through all the cells of a sweep before the next one starts, or beside it
//! on another thread (`super::sweep`). Its loops take the eight at once and
//! avoid branches; that, and never having to fetch the rest, is what makes
//! thirty years of a large map quick to run again.

use super::ground::Ground;
use super::stops::Stops;
use super::sweep::{Fade, Visit};
use super::{DEMAND_UNIT, MAX_PRICE, PRICE_UNIT};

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

/// The part of a small pile that spoils in a year, where nobody fetches it, so many years
/// into a game: of a cargo with this factor.
pub fn spoils_in_a_year(years: i32, factor: f32) -> f64 {
    let kept = 1.0 - waste_rate(years) * f64::from(factor) / UPDATES;
    1.0 - crate::exact::rounded::power(kept.max(0.0), UPDATES as u32)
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

/// Cargoes in a plane.
pub(super) const LANES: usize = 8;
pub(super) type Lanes<T> = [T; LANES];

/// The yearly fall of a price where nothing is wanted: with no stock, and what
/// five loads or more add.
const FALL: (f64, f64) = (-0.2, 0.3);
const FALL_WHERE_MADE: (f64, f64) = (-0.35, 0.2);
/// The same where a station here can send the cargo for more (`0x0042cbb0`).
const FALL_AT_STATION: (f64, f64) = (-0.07, 0.07);
/// A stock no larger than this is gone.
const DUST: f64 = 0.0005;

/// Eight cargoes in every cell.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Plane {
    /// The cargo in each lane.
    pub cargo: Lanes<Option<usize>>,
    /// By cell.
    pub price: Vec<Lanes<u16>>,
    pub demand: Vec<Lanes<u16>>,
    pub stock: Vec<Lanes<f32>>,
    /// Loads wasted since the run began.
    pub wasted: Lanes<f64>,
    /// Derived, a bit for each lane: what an industry in a cell makes, and what
    /// a factory there takes in.
    pub makes: Vec<u8>,
    pub takes: Vec<u8>,
    pub rates: Rates,
}

/// What the updates of eight cargoes need of their kinds, the year and the
/// economy. A lane whose cargo is not on the map has numbers that change
/// nothing.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct Rates {
    /// A bit for each lane whose cargo is on the map now.
    pub active: u8,
    /// The part of a stock kept at an update, and the stock that is dust.
    kept: Lanes<f64>,
    dust: Lanes<f64>,
    /// The yearly fall of a price where nothing is wanted ([`FALL`]).
    fall: Lanes<f64>,
    more: Lanes<f64>,
    /// How much dearer than another a cargo is to move for its price
    /// (`+0x52` of the original's cargo).
    heavy: Lanes<f64>,
    /// The same as the original keeps it, for the stations.
    pub heavy_kept: Lanes<f32>,
    /// The base price in the present economy, and the prices it is held
    /// between.
    par: Lanes<f64>,
    limits: Lanes<(f64, f64)>,
    /// How far a price moves at an update, of a year's way.
    speed: f64,
    /// What events make of a price where somebody reads it (`0x00437d20`).
    pub shown: Lanes<f64>,
}

impl Rates {
    /// `years` is how long the game has run; each lane's cargo is its base
    /// price and factor, `None` when it is not on the map.
    pub(super) fn new(
        years: i32,
        economy: usize,
        warm: bool,
        cargo: Lanes<Option<(f32, f32)>>,
    ) -> Rates {
        let waste = waste_rate(years);
        let mut rates = Rates {
            speed: if warm { WARM_UP_SPEED } else { 1.0 } / UPDATES,
            kept: [1.0; LANES],
            dust: [-1.0; LANES],
            shown: [1.0; LANES],
            ..Rates::default()
        };
        for (lane, cargo) in cargo.into_iter().enumerate() {
            let Some((price, factor)) = cargo else {
                continue;
            };
            let factor = f64::from(factor);
            let par = ECONOMY_PRICE[economy] * f64::from(price);
            let (lowest, highest) = price_limits(price);
            rates.active |= 1 << lane;
            rates.kept[lane] = 1.0 - waste * factor / UPDATES;
            rates.dust[lane] = DUST;
            (rates.fall[lane], rates.more[lane]) = FALL;
            rates.heavy[lane] = factor / 8064.0 * 1.6 / 0.00016 + 1.0;
            rates.heavy_kept[lane] = rates.heavy[lane] as f32;
            rates.par[lane] = par;
            rates.limits[lane] = (par * lowest, par * highest);
        }
        rates
    }
}

/// Whole numbers below a value that is not negative and under 2^31, as `as`
/// gives them, but without the branches for values that do not fit.
#[inline(always)]
fn floor(value: f64) -> u32 {
    // At 2^52 an f64 has no room for a fraction.
    const WHOLE: f64 = 4_503_599_627_370_496.0;
    let near = value + WHOLE;
    let low = if near - WHOLE > value {
        near - 1.0
    } else {
        near
    };
    low.to_bits() as u32
}

/// Lets a demand fade by 1/24. A small one goes in steps of two, when `chance`
/// from 0 to 24 is low.
pub(super) fn fade(demand: u16, chance: impl FnOnce() -> i32) -> u16 {
    if demand > 48 {
        whole(f64::from(demand) * f64::from(0.958_333_3_f32)) as u16
    } else if chance() <= i32::from(demand / 2) {
        demand.saturating_sub(2)
    } else {
        demand
    }
}

/// The edges a cell looks over, by the number drawn for it. Above 27,000 there
/// is no limit.
pub(super) fn look_limit(draw: i32) -> i32 {
    if draw > NO_LIMIT_ABOVE {
        i32::MAX
    } else {
        draw
    }
}

/// The far looks open to a cell in the warm-up, a bit for each direction, by
/// the stocks of the map's first three cargoes.
pub(super) fn far_looks(stock: &[f32; 3], limit: i32) -> u8 {
    (0..8).fold(0, |open, way| {
        open | u8::from(far_look_distance(stock, way) <= limit) << way
    })
}

/// What all planes of a sweep share.
#[derive(Clone, Copy)]
pub(super) struct Around<'a> {
    pub ground: &'a Ground,
    pub stops: &'a Stops,
}

impl Plane {
    /// The price of a load as it is read, in dollars (`0x0042c960`).
    #[inline(always)]
    pub(super) fn shown(&self, cell: usize, lane: usize) -> i32 {
        whole(f64::from(i32::from(self.price[cell][lane]) * PRICE_UNIT) * self.rates.shown[lane])
    }

    /// Updates the cells of a sweep one after another: `0x0042d580`. `far` has
    /// the far looks open to each visit, and is written by the plane that
    /// holds the cargoes they depend on, the `lead`.
    pub(super) fn sweep(
        &mut self,
        around: Around,
        visits: &[Visit],
        fades: &[Fade],
        far: &mut Far,
    ) {
        let mut fades = fades.iter().peekable();
        for (number, visit) in visits.iter().enumerate() {
            let cell = visit.cell as usize;
            let old = self.price[cell];
            let sold_on = if visit.stop {
                around.stops.sold_on(self, cell)
            } else {
                0
            };
            self.waste_and_fall(cell, sold_on);
            // The few that are wanted, one by one.
            while let Some(fade) = fades.next_if(|fade| fade.visit as usize == number) {
                let lane = usize::from(fade.lane);
                self.price[cell][lane] = self.wanted_price(cell, lane, old[lane]);
                self.demand[cell][lane] = fade.left;
            }
            if visit.stop {
                around.stops.pull(self, cell);
            }
            let far = match far {
                Far::None => 0,
                Far::Lead(open) => {
                    let stock = [0, 1, 2].map(|lane| self.stock[cell][lane]);
                    let looks = far_looks(&stock, visit.limit) & visit.far;
                    open.push(looks);
                    looks
                }
                Far::Read(open) => open[number],
            };
            self.spread(around.ground, visit, far);
            if visit.stop {
                around.stops.hold(self, cell, visit.quarter);
            }
        }
    }

    /// Lets the stock of a cell waste, and moves every price as if nothing were
    /// wanted.
    #[inline(always)]
    fn waste_and_fall(&mut self, cell: usize, sold_on: u8) {
        let rates = &self.rates;
        let stock = &mut self.stock[cell];
        if *stock == [0.0; LANES] {
            // Nothing to waste.
        } else if stock.iter().all(|stock| *stock <= 3.0) {
            waste_little(stock, &mut self.wasted, &rates.kept, &rates.dust);
        } else {
            waste(stock, &mut self.wasted, &rates.kept, &rates.dust);
        }
        let (mut fall, mut more) = (rates.fall, rates.more);
        for lane in bits(self.makes[cell] & rates.active) {
            (fall[lane], more[lane]) = FALL_WHERE_MADE;
        }
        for lane in bits(sold_on & rates.active) {
            (fall[lane], more[lane]) = FALL_AT_STATION;
        }
        fall_by(&mut self.price[cell], stock, &fall, &more, rates.speed);
    }

    /// The next price of a cargo that is wanted in the cell (`0x0042ce00`).
    fn wanted_price(&self, cell: usize, lane: usize, old: u16) -> u16 {
        let rates = &self.rates;
        let stock = f64::from(self.stock[cell][lane]);
        let wanted = f64::from(self.demand[cell][lane]) / DEMAND_UNIT;
        let supply = stock / wanted;
        let mut pull = wanted_pull(supply);
        if pull > 0.0 && self.takes[cell] >> lane & 1 == 1 {
            pull *= 1.8;
            if wanted >= 2.5 {
                pull *= 1.6;
            }
        }
        let old = i32::from(old) * PRICE_UNIT;
        let shown = whole(f64::from(old) * rates.shown[lane]);
        let dearness = f64::from(shown) / rates.par[lane];
        if dearness < 1.0 && pull > 0.0 {
            pull *= (1.0 - dearness) * 1.5 + 1.0;
        }
        if dearness > 1.0 && pull < 0.0 {
            pull *= (dearness + 0.5) / 1.5;
        }
        if pull > 0.0 && supply > 0.001 {
            pull *= 0.8;
        }
        let mut price = whole((pull * rates.speed + 1.0) * f64::from(old));
        let (lowest, highest) = rates.limits[lane];
        if f64::from(price) < lowest {
            price = whole(lowest);
        } else if f64::from(price) > highest {
            // A price over the highest eases down, or creeps up to $10,000
            // over it while there is nothing to be had.
            let cap = whole(highest);
            let eased = if supply < 0.001 {
                old + 1000
            } else {
                old - 3000
            };
            price = price.min(eased.clamp(cap, cap + 10_000));
        }
        (price / PRICE_UNIT).min(MAX_STORED) as u16
    }

    /// Looks for the neighbour that pays best for each cargo and sends goods
    /// there (`0x0042c1b0`).
    #[inline(always)]
    fn spread(&mut self, ground: &Ground, visit: &Visit, far: u8) {
        let cell = visit.cell as usize;
        let own = self.price[cell];
        let mut toll: Lanes<u16> = [0; LANES];
        tolls(&mut toll, &self.rates.heavy, &own);
        // For each lane the largest gain and the look it is at: a direction,
        // or 8 more for the cell four away.
        let (mut gain, mut best): (Lanes<i16>, Lanes<i16>) = ([0; LANES], [0; LANES]);
        let edges = &ground.edges[cell];
        let looks = bits(visit.near).map(|way| {
            let there = &self.price[ground.next(cell, way, 1)];
            (way as i16, edges[way], &there[..])
        });
        compare(&mut gain, &mut best, &toll, &own, looks);
        if far != 0 {
            let edges = &ground.far_edges[cell];
            let there = |way| &self.price[ground.next(cell, way, 4)];
            let hard = |way: &usize| edges[*way] > u32::from(u16::MAX);
            let looks = bits(far)
                .filter(|way| !hard(way))
                .map(|way| (way as i16 + 8, edges[way] as u16, &there(way)[..]));
            compare(&mut gain, &mut best, &toll, &own, looks);
            // Over mountains, where a distance does not fit 16 bits. Among
            // equal gains the first look counts.
            for way in bits(far).filter(hard) {
                for lane in 0..LANES {
                    let more = i32::from(there(way)[lane]) - i32::from(own[lane]);
                    let new = (more - loss(edges[way], toll[lane])).max(0) as i16;
                    let look = way as i16 + 8;
                    if new > gain[lane] || new == gain[lane] && new > 0 && look < best[lane] {
                        (gain[lane], best[lane]) = (new, look);
                    }
                }
            }
        }
        for lane in 0..LANES {
            if gain[lane] > 0 && self.rates.active >> lane & 1 == 1 {
                let way = best[lane] as usize % 8;
                let (steps, distance) = if best[lane] >= 8 {
                    (4, ground.far_edges[cell][way])
                } else {
                    (1, u32::from(edges[way]))
                };
                let next = ground.next(cell, way, steps);
                self.send(cell, next, lane, loss(distance, toll[lane]));
            }
        }
    }

    /// `0x0042bf80`.
    fn send(&mut self, from: usize, to: usize, lane: usize, loss: i32) {
        self.price[from][lane] = (i32::from(self.price[to][lane]) - loss).max(0) as u16;
        let held = self.stock[from][lane];
        if held == 0.0 {
            return;
        }
        let stock = f64::from(held);
        let mut moved = stock * MOVED;
        if self.makes[from] >> lane & 1 == 1 && stock - moved < 0.601 {
            moved *= 0.25;
        }
        if stock < f64::from(self.demand[from][lane]) / DEMAND_UNIT {
            moved *= 0.4;
        }
        let moved = moved as f32;
        self.stock[from][lane] = held - moved;
        self.stock[to][lane] += moved;
    }

    /// Lifts a price in a cell a station sells from to the station's less the
    /// way there (`0x0042c080`).
    pub(super) fn lift(&mut self, cell: usize, lane: usize, station: u16, distance: f32) {
        let own = self.price[cell][lane];
        let heavy = f64::from(self.rates.heavy_kept[lane]);
        let toll = ((heavy * f64::from(own) * 0.00016 + 2.2) / 16.0) as f32;
        let price = i32::from(station) - whole(f64::from(toll) * f64::from(distance));
        self.price[cell][lane] = i32::from(own).max(price) as u16;
    }
}

/// The far looks of a sweep's visits.
pub(super) enum Far<'a> {
    /// Cells look no further than their neighbours.
    None,
    /// To be worked out from this plane's first three lanes.
    Lead(&'a mut Vec<u8>),
    Read(&'a [u8]),
}

/// What a way of `distance` takes off a price. The shift by 12 also turns
/// dollars into price units.
fn loss(distance: u32, toll: u16) -> i32 {
    ((distance * u32::from(toll)) >> 12) as i32
}

/// The least of the losses that are cut. No price reaches it.
const TOO_FAR: u16 = MAX_PRICE + 1;

/// The set bits of a set of lanes or directions, lowest first.
pub(super) fn bits(mut set: u8) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        let bit = (set != 0).then(|| set.trailing_zeros() as usize)?;
        set &= set - 1;
        Some(bit)
    })
}

// The loops over the lanes. Each is a function that does not know how many
// there are and is not put into its caller: only so does the compiler use
// vector instructions, and take the rows to be apart.

/// Lets stocks waste where none is above 3 loads, as almost everywhere.
#[inline(never)]
fn waste_little(stock: &mut [f32], wasted: &mut [f64], kept: &[f64], dust: &[f64]) {
    for ((stock, wasted), (kept, dust)) in stock.iter_mut().zip(wasted).zip(kept.iter().zip(dust)) {
        let left = (kept * f64::from(*stock)) as f32;
        let left = if f64::from(*stock) <= *dust {
            0.0
        } else {
            left
        };
        *wasted += f64::from(*stock) - f64::from(left);
        *stock = left;
    }
}

/// Lets stocks waste and counts what is gone.
#[inline(never)]
fn waste(stock: &mut [f32], wasted: &mut [f64], kept: &[f64], dust: &[f64]) {
    for ((stock, wasted), (kept, dust)) in stock.iter_mut().zip(wasted).zip(kept.iter().zip(dust)) {
        let left = keep(*stock, *kept, *dust);
        *wasted += f64::from(*stock) - f64::from(left);
        *stock = left;
    }
}

/// Moves prices as if nothing were wanted.
#[inline(never)]
fn fall_by(price: &mut [u16], stock: &[f32], fall: &[f64], more: &[f64], speed: f64) {
    for ((price, stock), (fall, more)) in price.iter_mut().zip(stock).zip(fall.iter().zip(more)) {
        let stock = f64::from(*stock);
        let full = if stock < 5.0 { stock } else { 5.0 } / 5.0;
        let part = (fall - full * more) * speed + 1.0;
        *price = floor(part * f64::from(*price)) as u16;
    }
}

/// Dollars for a unit of distance, in 1/256: under 5,000 at any price.
#[inline(never)]
fn tolls(toll: &mut [u16], heavy: &[f64], own: &[u16]) {
    for ((toll, heavy), own) in toll.iter_mut().zip(heavy).zip(own) {
        *toll = floor((heavy * f64::from(*own) * 0.00016 + 2.2) * 256.0) as u16;
    }
}

/// Finds the look that gains most over `own`, of a number, a distance and the
/// prices there each.
#[inline(never)]
fn compare<'a>(
    gain: &mut [i16],
    best: &mut [i16],
    toll: &[u16],
    own: &[u16],
    looks: impl Iterator<Item = (i16, u16, &'a [u16])>,
) {
    for (look, distance, there) in looks {
        let rows = gain.iter_mut().zip(&mut *best).zip(toll);
        for (((gain, best), toll), (own, there)) in rows.zip(own.iter().zip(there)) {
            // The product in halves, for which there are instructions. A loss
            // that does not fit is cut to one above every price, so nothing
            // goes there.
            let high = ((u32::from(distance) * u32::from(*toll)) >> 16) as u16;
            let low = distance.wrapping_mul(*toll);
            let loss = high.min(TOO_FAR >> 4) << 4 | low >> 12;
            let new = (there.wrapping_sub(*own) as i16).saturating_sub(loss as i16);
            let better = -i16::from(new > *gain);
            *gain = new.max(*gain);
            *best = look & better | *best & !better;
        }
    }
}

/// A stock after its waste, of which an update keeps the part `kept`. What
/// lies above 3 and 6 loads wastes again. All three wastes are worked out
/// every time, so that no branch is taken.
#[inline(always)]
fn keep(stock: f32, kept: f64, dust: f64) -> f32 {
    let waste = |stock: f32| (kept * f64::from(stock)) as f32;
    let once = waste(stock);
    let twice = waste(once);
    let thrice = waste(twice);
    let more = if twice > 6.0 { thrice } else { twice };
    let left = if once > 3.0 { more } else { once };
    if f64::from(stock) <= dust {
        0.0
    } else {
        left
    }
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
        assert_eq!(keep(0.0004, 0.9, DUST), 0.0);
        assert_eq!(keep(0.0004, 1.0, -1.0), 0.0004);
        assert_eq!(keep(2.0, 0.5, DUST), 1.0);
        assert_eq!(keep(8.0, 0.5, DUST), 2.0);
        assert_eq!(keep(32.0, 0.5, DUST), 4.0);
        let near = |years: i32, rate: f64| (waste_rate(years) - rate).abs() < 1e-9;
        assert!(near(-3, 0.3) && near(5, 0.3) && near(20, 0.6) && near(90, 0.6));
        // What a year leaves of a pile is what its 24 updates leave.
        let left = (0..24).fold(1.0f64, |left, _| left * (1.0 - 0.6 * 1.5 / UPDATES));
        assert!((spoils_in_a_year(30, 1.5) - (1.0 - left)).abs() < 1e-9);
    }
}
