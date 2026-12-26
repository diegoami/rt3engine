//! Arithmetic that gives the same bits on every machine. The four operations and square
//! roots do; what a system's library makes of the rest may differ in the last place, and
//! with that a game that is saved on one system would be another on the next.

use std::f64::consts::FRAC_PI_2;

/// The length of a vector, to the bit as glibc 2.35 to 2.39 have it (C. F. Borges, *An improved
/// algorithm for hypot(a, b)*), which older games made on Linux were measured with. The
/// library that programs for Windows are linked with differs from it in one length of eight,
/// and glibc itself in some from one release to another.
/// The parts are far from the largest and the least numbers there are.
pub(crate) fn hypot(x: f64, y: f64) -> f64 {
    /// Two to the power of -54.
    const NOTHING: f64 = 5.551_115_123_125_783e-17;
    let (x, y) = (x.abs(), y.abs());
    let (long, short) = if x < y { (y, x) } else { (x, y) };
    // Not a number, or no length to speak of on one side.
    if short.is_nan() || long.is_nan() || short <= long * NOTHING {
        return long + short;
    }
    let length = (long * long + short * short).sqrt();
    let (a, b) = if length <= 2.0 * short {
        let more = length - short;
        (
            long * (2.0 * more - long),
            (more - 2.0 * (long - short)) * more,
        )
    } else {
        let more = length - long;
        (
            2.0 * more * (long - 2.0 * short),
            (4.0 * more - short) * short + more * more,
        )
    };
    length - (a + b) / (2.0 * length)
}

/// What a quarter turn has beyond its nearest `f64`.
const REST: f64 = 6.123_233_995_736_766e-17;
/// The factors of the series for the sine and the cosine, from the last term they need up to
/// an eighth of a turn to the first after `x` and after 1.
const SINE: [f64; 8] = [
    1.0 / 355_687_428_096_000.0,
    -1.0 / 1_307_674_368_000.0,
    1.0 / 6_227_020_800.0,
    -1.0 / 39_916_800.0,
    1.0 / 362_880.0,
    -1.0 / 5_040.0,
    1.0 / 120.0,
    -1.0 / 6.0,
];
const COSINE: [f64; 8] = [
    1.0 / 20_922_789_888_000.0,
    -1.0 / 87_178_291_200.0,
    1.0 / 479_001_600.0,
    -1.0 / 3_628_800.0,
    1.0 / 40_320.0,
    -1.0 / 720.0,
    1.0 / 24.0,
    -0.5,
];

/// The sine and the cosine of an angle of a few turns at most, to about 1e-15.
pub(crate) fn sine_and_cosine(angle: f64) -> [f64; 2] {
    let quarters = (angle / FRAC_PI_2).round();
    let x = angle - quarters * FRAC_PI_2 - quarters * REST;
    let square = x * x;
    let series = |factors: [f64; 8]| {
        let sum = factors.into_iter();
        sum.fold(0.0, |sum, factor| sum * square + factor) * square
    };
    let (sine, cosine) = (x + x * series(SINE), 1.0 + series(COSINE));
    match (quarters as i64).rem_euclid(4) {
        0 => [sine, cosine],
        1 => [cosine, -sine],
        2 => [-sine, -cosine],
        _ => [-cosine, sine],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::SplitMix64;

    /// Bits that every machine comes to: measured on Linux and under Wine, and equal to
    /// glibc 2.39 in all of these. Later ones round some lengths otherwise, so that the
    /// library is looked at here for being near alone.
    #[test]
    fn a_length_is_the_same_on_every_machine() {
        let mut draws = SplitMix64::new(77);
        let mut sum = 0_u64;
        for turn in 0..200_000 {
            let scale = [20_000.0, 1.0, 1e-3, 300.0][turn % 4];
            let x = (draws.unit() - 0.5) * scale;
            let y = (draws.unit() - 0.5) * 20_000.0 / (1.0 + (turn % 7) as f64 * 50.0);
            let own = hypot(x, y);
            assert!(own.to_bits().abs_diff(x.hypot(y).to_bits()) <= 1, "{x} {y}");
            sum = (sum ^ own.to_bits()).wrapping_mul(0x100_0000_01b3);
        }
        assert_eq!(sum, 8_287_566_615_851_230_519);
        assert_eq!(hypot(3.0, -4.0), 5.0);
        assert_eq!((hypot(0.0, 0.0), hypot(-7.5, 0.0)), (0.0, 7.5));
        assert!(hypot(f64::NAN, 1.0).is_nan());
    }

    /// Beside those of the platform the test runs on, in the single precision that a game
    /// is drawn by.
    #[test]
    fn it_is_the_platforms_in_single_precision() {
        let mut draws = SplitMix64::new(616);
        let turn = f64::from(std::f32::consts::TAU);
        let degrees = (0..360)
            .map(|degree| f64::from(degree) * (1.0 / 180.0) * f64::from(std::f32::consts::PI));
        // Every angle a farm outside a town can have, and others.
        let farms = (0..=1_000).map(|part| f64::from((f64::from(part) / 1_000.0 * turn) as f32));
        let drawn = (0..500_000)
            .map(|_| f64::from(draws.between(-1_000_000_000, 1_000_000_000)) / 1e9 * 2.0 * turn);
        let mut sum = 0_u64;
        for angle in degrees.chain(farms).chain(drawn) {
            let [sine, cosine] = sine_and_cosine(angle);
            for (own, theirs) in [(sine, angle.sin()), (cosine, angle.cos())] {
                assert!((own - theirs).abs() < 1e-15, "{angle}: {own} {theirs}");
                assert_eq!(own as f32, theirs as f32, "{angle}");
                sum = (sum ^ own.to_bits()).wrapping_mul(0x100_0000_01b3);
            }
        }
        // The bits that every machine comes to.
        assert_eq!(sum, 12_770_721_395_925_564_505);
    }
}
