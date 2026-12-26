//! Angles in single precision as ViewPoint and GlobalView work them out. Their
//! results differ from exact ones in the last places, which can be seen in what
//! they print.
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, FRAC_PI_8, PI};

/// The sum of the powers of a number, the highest one first.
fn powers(x: f32, factors: &[f32]) -> f32 {
    factors.iter().fold(0.0, |sum, factor| sum * x + factor)
}

/// The angle of a place seen from zero.
pub(super) fn angle(y: f32, x: f32) -> f32 {
    const NOTHING: f32 = 5e-11;
    /// Up to which slopes there is a base angle, its slope turned over, and it.
    const BASES: [(f32, f32, f32); 3] =
        [(0.668_178_6, 1.0 / 0.414_213_57, FRAC_PI_8), (1.496_605_8, 1.0, FRAC_PI_4), (5.027_339_5, 1.0 / 2.414_213_7, 1.178_097_2)];
    const FLAT: f32 = 0.198_912_37;
    if x.abs() <= NOTHING {
        return if y.abs() <= NOTHING { 0.0 } else { FRAC_PI_2.copysign(y) };
    }
    let slope = (y / x).abs();
    let (rest, base) = if slope < FLAT {
        (slope, 0.0)
    } else if let Some(&(_, over, base)) = BASES.iter().find(|(most, ..)| slope < *most) {
        (over - (over * over + 1.0) / (over + slope), base)
    } else {
        (-1.0 / slope, FRAC_PI_2)
    };
    let turned = powers(rest * rest, &[-0.134_450_64, 0.199_795_28, -0.333_331_73, 1.0]) * rest + base;
    match (x < 0.0, y < 0.0) {
        (false, false) => turned,
        (false, true) => -turned,
        (true, false) => PI - turned,
        (true, true) => turned - PI,
    }
}

/// The sine and the cosine of an angle up to a quarter turn.
pub(super) fn sine_cosine(angle: f32) -> (f32, f32) {
    let cosine = |angle: f32| powers(angle * angle, &[0.000_023_153_932, -0.001_385_370_4, 0.041_663_583, -0.499_999_05, 0.999_999_94]);
    (cosine((FRAC_PI_2 - angle).abs()), cosine(angle))
}
