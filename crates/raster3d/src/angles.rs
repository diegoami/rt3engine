//! The camera's angle tables (declared; milestone 10 claim C1).
//!
//! The tables live with the view state they belong to
//! (`client_core::view`): the camera turns about the vertical in whole yaw
//! steps and looks down at one of a few pitch presets. Both are tables, not
//! free angles, so here a sine and cosine are integers in units of 2⁻³⁰:
//! rounded once from the scene's deterministic [`sin_cos`], the same on
//! every platform, and every later step of the projection is integer
//! arithmetic.
//!
//! [`sin_cos`]: client_core::scene::sin_cos

use client_core::scene::sin_cos;
pub use client_core::view::{DEFAULT_PITCH, DEFAULT_YAW, PITCH_DEGREES, YAW_STEPS};

/// The unit of the fixed-point sine and cosine: 2⁻³⁰.
pub const ANGLE_UNIT: f64 = 1_073_741_824.0;

fn fixed(value: f64) -> i64 {
    (value * ANGLE_UNIT).round() as i64
}

/// The sine and cosine of yaw `step`, in units of 2⁻³⁰. Any `step` is
/// taken modulo [`YAW_STEPS`].
pub fn yaw(step: u8) -> (i64, i64) {
    let step = step % YAW_STEPS;
    let (sin, cos) = sin_cos(f64::from(step) * (std::f64::consts::PI / 16.0));
    (fixed(sin), fixed(cos))
}

/// The sine and cosine of the pitch preset `index`, in units of 2⁻³⁰. Any
/// `index` is taken modulo the presets.
pub fn pitch(index: u8) -> (i64, i64) {
    let degrees = PITCH_DEGREES[(index as usize) % PITCH_DEGREES.len()];
    let (sin, cos) = sin_cos(f64::from(degrees) * (std::f64::consts::PI / 180.0));
    (fixed(sin), fixed(cos))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: i64 = 1 << 30;

    #[test]
    fn the_cardinal_yaws_are_exact() {
        assert_eq!(yaw(0), (0, ONE));
        assert_eq!(yaw(8), (ONE, 0));
        assert_eq!(yaw(16), (0, -ONE));
        assert_eq!(yaw(24), (-ONE, 0));
        // A step is modulo the turn, and 45 degrees has equal parts.
        assert_eq!(yaw(32), yaw(0));
        assert_eq!(yaw(4).0, yaw(4).1);
    }

    #[test]
    fn every_table_entry_is_a_unit_vector_to_within_rounding() {
        for step in 0..YAW_STEPS {
            let (sin, cos) = yaw(step);
            let norm = (sin as f64 / ANGLE_UNIT).hypot(cos as f64 / ANGLE_UNIT);
            assert!((norm - 1.0).abs() < 1e-9, "yaw {step}: {norm}");
        }
        for index in 0..PITCH_DEGREES.len() as u8 {
            let (sin, cos) = pitch(index);
            let norm = (sin as f64 / ANGLE_UNIT).hypot(cos as f64 / ANGLE_UNIT);
            assert!((norm - 1.0).abs() < 1e-9, "pitch {index}: {norm}");
            assert!(sin > 0 && cos > 0, "pitch {index} looks down");
        }
        assert_eq!(pitch(0), pitch(5), "the pitch index is modulo the presets");
    }
}
