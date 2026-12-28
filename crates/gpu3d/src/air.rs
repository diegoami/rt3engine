//! What is about a building: the earth worn under it, the smoke over its chimneys, and its
//! lamps at night.

use client_core::WorldPoint;

/// Smoke over one place, as puffs that rise one after another, grow, and thin out. The card
/// makes them itself, by the clock of [`crate::Card::blow`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Smoke {
    /// `[x, height, z]` in world units.
    pub at: [f64; 3],
    /// How far up it goes, in world units.
    pub tall: f64,
    /// How far a puff's picture reaches to each side at first and at last, in world units.
    pub sizes: [f64; 2],
    /// Its colour at first and at last.
    pub colours: [[u8; 3]; 2],
    /// How much of it shows at most, 0 to 1.
    pub dense: f64,
    pub picture: Puff,
    /// How many seconds a puff is there, and how many are there at a time, [`PUFFS`] at most.
    pub life: f64,
    pub puffs: u32,
    /// Where a puff is at its end beside where it began, over the ground: what lets it out
    /// has gone on meanwhile.
    pub drift: [f64; 2],
    /// Its own share of a puff's time, 0 to 1, that no two go together.
    pub own: f64,
}

/// What a puff's picture is, on the original's sheet of particles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Puff {
    Smoke,
    Steam,
    /// It flashes once in its life, for as many seconds as its [`Smoke::tall`], and lights
    /// itself.
    Spark,
}

/// So many puffs a place of smoke has at most.
pub const PUFFS: u32 = 28;

/// The numbers of one place of smoke: eighteen.
pub(crate) const SMOKE_BYTES: u64 = 72;

/// All of them for the card.
pub(crate) fn smokes(all: &[Smoke]) -> Vec<f64> {
    let one = |smoke: &Smoke| {
        let part = |nth: usize| smoke.colours[nth].map(|part| f64::from(part) / 255.0);
        let ([r0, g0, b0], [r1, g1, b1]) = (part(0), part(1));
        let [x, y, z] = smoke.at;
        let picture = f64::from(smoke.picture as u8);
        let [first, last] = smoke.sizes;
        let puffs = f64::from(smoke.puffs.clamp(1, PUFFS));
        let life = smoke.life.max(0.1);
        let [east, north] = smoke.drift;
        [
            [x, y, z, smoke.tall, first, last],
            [smoke.dense, picture, r0, g0, b0, r1],
            [
                g1,
                b1,
                east,
                north,
                life,
                puffs + smoke.own.clamp(0.0, 0.99),
            ],
        ]
        .concat()
    };
    all.iter().flat_map(one).collect()
}

/// A lamp, which is on at night: a point that glows, or a cone of light too.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lamp {
    /// `[x, height, z]` in world units.
    pub at: [f64; 3],
    pub colour: [f64; 3],
    /// How bright it is, 0 to 1.
    pub strength: f64,
    /// Where its cone goes to from there, and how wide the cone is at that end.
    pub cone: Option<([f64; 3], f64)>,
}

/// The numbers of a glow or of a cone: twelve.
pub(crate) const LAMP_BYTES: u64 = 48;

/// All lamps for the card: a glow for each, and the cones after them.
pub(crate) fn lamps(all: &[Lamp]) -> Vec<f64> {
    let glows = all.iter().map(|lamp| (lamp, [0.0; 3], 0.0));
    let cone = |lamp: &Lamp| {
        let (to, wide) = lamp.cone?;
        Some((to, wide.max(0.1)))
    };
    let cones = all
        .iter()
        .filter_map(|lamp| cone(lamp).map(|(to, wide)| (lamp, to, wide)));
    let one = |(lamp, to, wide): (&Lamp, [f64; 3], f64)| {
        let ([x, y, z], [r, g, b]) = (lamp.at, lamp.colour);
        [
            x,
            y,
            z,
            lamp.strength,
            to[0],
            to[1],
            to[2],
            wide,
            r,
            g,
            b,
            0.0,
        ]
    };
    glows.chain(cones).flat_map(one).collect()
}

/// Worn earth under a building: the box about it, in world units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Worn {
    pub at: WorldPoint,
    /// Where the building's own `y` goes, over the ground; of any length but none.
    pub along: WorldPoint,
    /// Half its sides across and along that.
    pub half: [f64; 2],
}

/// The colour of worn earth, and how much of it shows in the middle; and by how much the
/// picture's fourth value grows there, which keeps the grain away. Measured in a game the
/// original saved (`docs/evidence/gpu3d-v1.md`).
const EARTH: [f64; 3] = [88.0, 78.0, 41.0];
const EARTH_SHARE: f64 = 0.93;
const EARTH_GRAIN: f64 = 60.0;

/// The picture of a map's ground, the north row first, with worn earth in it: all of it in
/// the middle of a box, half at its sides, and none beyond. `sides` are the map's.
pub(crate) fn wear(side: usize, rgba: &[u8], sides: [f64; 2], worn: &[Worn]) -> Vec<u8> {
    let texel = sides.map(|long| long / side as f64);
    let mut shares = vec![0.0f64; side * side];
    for one in worn {
        let long = one.along[0].hypot(one.along[1]);
        let whole = long.is_finite() && long > 0.0 && one.half.iter().all(|half| *half > 0.0);
        if !whole {
            continue;
        }
        let along = one.along.map(|part| part / long);
        let far = one.half[0].hypot(one.half[1]);
        let range = |axis: usize| {
            let end = |by: f64| ((one.at[axis] + by) / texel[axis]).clamp(0.0, side as f64);
            end(-far) as usize..end(far).ceil() as usize
        };
        for north in range(1) {
            for east in range(0) {
                let x = (east as f64 + 0.5) * texel[0] - one.at[0];
                let z = (north as f64 + 0.5) * texel[1] - one.at[1];
                let across = (x * along[1] - z * along[0]) / one.half[0];
                let on = (x * along[0] + z * along[1]) / one.half[1];
                if across.abs() <= 1.0 && on.abs() <= 1.0 {
                    let share = (1.0 - 0.5 * across * across) * (1.0 - 0.5 * on * on);
                    let here = &mut shares[(side - 1 - north) * side + east];
                    *here = here.max(share);
                }
            }
        }
    }
    let mut out = rgba.to_vec();
    for (texel, share) in out.as_chunks_mut::<4>().0.iter_mut().zip(shares) {
        if share > 0.0 {
            for (part, earth) in texel.iter_mut().zip(EARTH) {
                let was = f64::from(*part);
                *part = (was + (earth - was) * share * EARTH_SHARE).round() as u8;
            }
            texel[3] = (f64::from(texel[3]) + share * EARTH_GRAIN).min(255.0) as u8;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A map of 8 by 8 texels of 10 units.
    fn worn(worn: &[Worn]) -> Vec<[u8; 4]> {
        let plain = [40, 80, 30, 128].repeat(64);
        let out = wear(8, &plain, [80.0, 80.0], worn);
        out.as_chunks::<4>().0.to_vec()
    }

    #[test]
    fn earth_is_worn_in_the_box_north_up_and_most_in_its_middle() {
        let box_ = Worn {
            at: [25.0, 15.0],
            along: [0.0, 1.0],
            half: [20.0, 10.0],
        };
        let all = worn(&[box_]);
        let at = |east: usize, north: usize| all[(7 - north) * 8 + east];
        assert_eq!(at(2, 1), [85, 78, 40, 188]);
        assert!(at(3, 1)[0] < at(2, 1)[0] && at(4, 1)[0] < at(3, 1)[0]);
        assert_eq!(at(4, 1), at(0, 1), "the same to both sides");
        for (east, north) in [(5, 1), (2, 3), (2, 5), (7, 7)] {
            assert_eq!(at(east, north), [40, 80, 30, 128], "{east}, {north}");
        }
        // A quarter turn, and two in one place are no more than one.
        let turned = Worn {
            along: [3.0, 0.0],
            half: [10.0, 20.0],
            ..box_
        };
        assert_eq!(worn(&[turned]), all);
        assert_eq!(worn(&[box_, box_]), all);
    }

    #[test]
    fn what_is_no_box_or_off_the_map_wears_nothing() {
        let plain = worn(&[]);
        let box_ = Worn {
            at: [-50.0, 200.0],
            along: [0.0, 1.0],
            half: [20.0, 10.0],
        };
        let none = Worn {
            at: [40.0, 40.0],
            along: [0.0, 0.0],
            ..box_
        };
        assert_eq!(worn(&[box_, none]), plain);
    }
}
