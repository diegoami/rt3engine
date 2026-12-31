//! Sines, angles and powers rounded as they should be: the number nearest to the true value,
//! which is one and the same whoever computes it (#757,
//! `docs/evidence/same-on-every-machine-v1.md`).
//!
//! Everything is computed in two parts, the second what the first leaves over: some 32 digits.
//! The sum of the two is then rounded once. Nothing but the four operations and square roots
//! is used, and no processor's own way of doing two of them at once.

/// A number in two parts, the second at most half a unit in the last place of the first.
#[derive(Debug, Clone, Copy)]
struct Twice(f64, f64);

const HALF_TURN: Twice = Twice(std::f64::consts::PI, 1.224_646_799_147_353_2e-16);
/// A quarter turn in three parts and the rest of it.
const QUARTER: [f64; 3] = [
    std::f64::consts::FRAC_PI_2,
    6.123_233_995_736_766e-17,
    -1.497_384_904_859_169_8e-33,
];

/// One over 27! down to one over 3!, with the signs of the sine's series.
const SINES: [Twice; 13] = [
    Twice(-9.183689863795546e-29, -1.4303150396787322e-45),
    Twice(6.446950284384474e-26, -1.9330404233703465e-42),
    Twice(-3.868170170630684e-23, 8.843177655482344e-40),
    Twice(1.9572941063391263e-20, -1.3643503830087908e-36),
    Twice(-8.22063524662433e-18, -2.2141894119604265e-34),
    Twice(2.8114572543455206e-15, 1.6508842730861433e-31),
    Twice(-7.647163731819816e-13, -7.03872877733453e-30),
    Twice(1.6059043836821613e-10, 1.2585294588752098e-26),
    Twice(-2.505210838544172e-08, 1.448814070935912e-24),
    Twice(2.7557319223985893e-06, -1.858393274046472e-22),
    Twice(-0.0001984126984126984, -1.7209558293420705e-22),
    Twice(0.008333333333333333, 1.1564823173178714e-19),
    Twice(-0.16666666666666666, -9.25185853854297e-18),
];
/// One over 26! down to a half, with those of the cosine's.
const COSINES: [Twice; 13] = [
    Twice(-2.4795962632247976e-27, 1.2953730964765229e-43),
    Twice(1.6117375710961184e-24, -3.6846573564509766e-41),
    Twice(-8.896791392450574e-22, 7.911402614872376e-38),
    Twice(4.110317623312165e-19, 1.4412973378659527e-36),
    Twice(-1.5619206968586225e-16, -1.1910679660273754e-32),
    Twice(4.779477332387385e-14, 4.399205485834081e-31),
    Twice(-1.1470745597729725e-11, -2.0655512752830745e-28),
    Twice(2.08767569878681e-09, -1.20734505911326e-25),
    Twice(-2.755731922398589e-07, -2.3767714622250297e-23),
    Twice(2.48015873015873e-05, 2.1511947866775882e-23),
    Twice(-0.001388888888888889, 5.300543954373577e-20),
    Twice(0.041666666666666664, 2.3129646346357427e-18),
    Twice(-0.5, 0.0),
];

/// A sum and what its rounding left out.
fn sum(a: f64, b: f64) -> Twice {
    let all = a + b;
    let of_b = all - a;
    Twice(all, (a - (all - of_b)) + (b - of_b))
}

/// The same where the first is the longer.
fn joined(long: f64, short: f64) -> Twice {
    let all = long + short;
    Twice(all, short - (all - long))
}

/// A product and what its rounding left out.
fn product(a: f64, b: f64) -> Twice {
    /// Two to the power of 27, and one.
    const HALVES: f64 = 134_217_729.0;
    let halves = |x: f64| {
        let far = x * HALVES;
        let high = far - (far - x);
        (high, x - high)
    };
    let all = a * b;
    let ((a, a_low), (b, b_low)) = (halves(a), halves(b));
    let rest = ((a * b - all) + a * b_low + a_low * b) + a_low * b_low;
    Twice(all, rest)
}

impl Twice {
    fn of(x: f64) -> Twice {
        Twice(x, 0.0)
    }

    fn plus(self, other: Twice) -> Twice {
        let (long, short) = (sum(self.0, other.0), sum(self.1, other.1));
        let first = joined(long.0, long.1 + short.0);
        joined(first.0, first.1 + short.1)
    }

    fn turned(self) -> Twice {
        Twice(-self.0, -self.1)
    }

    fn times(self, other: Twice) -> Twice {
        let all = product(self.0, other.0);
        joined(all.0, all.1 + (self.0 * other.1 + self.1 * other.0))
    }

    fn over(self, other: Twice) -> Twice {
        let first = self.0 / other.0;
        let left = self.plus(other.times(Twice::of(first)).turned());
        let second = left.0 / other.0;
        let left = left.plus(other.times(Twice::of(second)).turned());
        let third = left.0 / other.0;
        joined(first, second).plus(Twice::of(third))
    }

    fn root(self) -> Twice {
        if self.0 <= 0.0 {
            return Twice::of(0.0);
        }
        let near = self.0.sqrt();
        let left = self.plus(product(near, near).turned());
        joined(near, left.0 / (2.0 * near))
    }

    /// The nearest number.
    fn rounded(self) -> f64 {
        self.0 + self.1
    }
}

/// The sine and the cosine of an angle.
fn both(angle: f64) -> [Twice; 2] {
    let quarters = (angle / QUARTER[0]).round();
    let taken = product(quarters, -QUARTER[0]);
    let x = sum(angle, taken.0)
        .plus(Twice::of(taken.1))
        .plus(product(quarters, -QUARTER[1]))
        .plus(product(quarters, -QUARTER[2]));
    let square = x.times(x);
    let series = |factors: &[Twice; 13]| {
        let first = factors[0];
        let rest = factors[1..].iter();
        rest.fold(first, |all, factor| all.times(square).plus(*factor))
            .times(square)
    };
    let sine = x.plus(x.times(series(&SINES)));
    let cosine = Twice::of(1.0).plus(series(&COSINES));
    match (quarters as i64).rem_euclid(4) {
        0 => [sine, cosine],
        1 => [cosine, sine.turned()],
        2 => [sine.turned(), cosine.turned()],
        _ => [cosine.turned(), sine],
    }
}

/// The sine and the cosine of an angle of no more than some thousand turns.
pub fn sin_cos(angle: f64) -> (f64, f64) {
    if angle == 0.0 {
        return (angle, 1.0);
    }
    if !angle.is_finite() {
        return (f64::NAN, f64::NAN);
    }
    let [sine, cosine] = both(angle);
    (sine.rounded(), cosine.rounded())
}

pub fn sin(angle: f64) -> f64 {
    sin_cos(angle).0
}

pub fn cos(angle: f64) -> f64 {
    sin_cos(angle).1
}

pub fn tan(angle: f64) -> f64 {
    if angle == 0.0 {
        return angle;
    }
    if !angle.is_finite() {
        return f64::NAN;
    }
    let [sine, cosine] = both(angle);
    sine.over(cosine).rounded()
}

/// The angle from 0 to a quarter turn of a point whose two parts are not below 0 and not
/// both 0.
fn angle_of(y: Twice, x: Twice) -> Twice {
    let (long, short) = if y.0 > x.0 { (y, x) } else { (x, y) };
    // Near it first, then twice by what the point is off that direction.
    let part = short.0 / long.0;
    let near = part * (std::f64::consts::FRAC_PI_4 + 0.273 * (1.0 - part));
    let [sine, cosine] = super::sine_and_cosine(near);
    let off = (short.0 * cosine - long.0 * sine) / (long.0 * cosine + short.0 * sine);
    let near = near + (off - off * off * off / 3.0);
    let [sine, cosine] = both(near);
    let across = short.times(cosine).plus(long.times(sine).turned());
    let along = long.times(cosine).plus(short.times(sine));
    let off = across.over(along);
    let angle = Twice::of(near)
        .plus(off)
        .plus(Twice::of(-off.0 * off.0 * off.0 / 3.0));
    if y.0 > x.0 {
        let quarter = Twice(QUARTER[0], QUARTER[1]);
        quarter.plus(angle.turned())
    } else {
        angle
    }
}

/// The angle of the point `(x, y)`, as `y.atan2(x)` gives it. Its parts are far from the
/// largest and the least numbers there are.
pub fn atan2(y: f64, x: f64) -> f64 {
    if y.is_nan() || x.is_nan() {
        return f64::NAN;
    }
    let back = x.is_sign_negative();
    let angle = if y == 0.0 {
        if back {
            std::f64::consts::PI
        } else {
            0.0
        }
    } else {
        let angle = angle_of(Twice::of(y.abs()), Twice::of(x.abs()));
        let angle = if back {
            HALF_TURN.plus(angle.turned())
        } else {
            angle
        };
        angle.rounded()
    };
    angle.copysign(y)
}

pub fn atan(slope: f64) -> f64 {
    atan2(slope, 1.0)
}

pub fn asin(part: f64) -> f64 {
    if part.is_nan() || part.abs() > 1.0 {
        return f64::NAN;
    }
    if part == 0.0 {
        return part;
    }
    let square = product(part, part);
    let along = Twice::of(1.0).plus(square.turned()).root();
    let angle = angle_of(Twice::of(part.abs()), along).rounded();
    angle.copysign(part)
}

/// `base` to a whole power that is not below 0.
pub fn power(base: f64, mut times: u32) -> f64 {
    let (mut all, mut square) = (Twice::of(1.0), Twice::of(base));
    while times > 0 {
        if times % 2 == 1 {
            all = all.times(square);
        }
        times /= 2;
        if times > 0 {
            square = square.times(square);
        }
    }
    all.rounded()
}
