//! Arithmetic that gives the same bits on every machine. The four operations and square
//! roots do; what a system's library makes of the rest may differ in the last place, and
//! with that a game that is saved on one system would be another on the next.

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
}
