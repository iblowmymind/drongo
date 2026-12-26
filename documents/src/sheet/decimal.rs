//! Numbers as spreadsheets reckon them: thirteen decimal digits, each
//! operation cut or rounded where Xerox's own arithmetic does it, because a
//! cell can show all thirteen.

use std::cmp::Ordering;

/// A number: `digits` has thirteen digits, the first of them before the
/// point, or is 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decimal {
    negative: bool,
    exponent: i32,
    digits: u64,
}

/// How many digits a number has.
pub const DIGITS: usize = 13;
/// The least and the first too great `digits`.
const LEAST: u64 = 1_000_000_000_000;
const FULL: u64 = LEAST * 10;

const fn of(exponent: i32, digits: u64) -> Decimal {
    Decimal { negative: false, exponent, digits }
}

const fn below(exponent: i32, digits: u64) -> Decimal {
    Decimal { negative: true, exponent, digits }
}

const ONE: Decimal = of(0, LEAST);
const TWO: Decimal = of(0, 2 * LEAST);
const THREE: Decimal = of(0, 3 * LEAST);
const HALF: Decimal = of(-1, 5 * LEAST);
const LN_2: Decimal = of(-1, 6_931_471_805_599);
const LN_4: Decimal = of(0, 1_386_294_361_120);
const LN_8: Decimal = of(0, 2_079_441_541_680);
const LN_10: Decimal = of(0, 2_302_585_092_994);
const LOG10_E: Decimal = of(-1, 4_342_944_819_033);
const LOG2_10: Decimal = of(0, 3_321_928_094_887);
const SQRT_2: Decimal = of(0, 1_414_213_562_373);
const HALF_PI: Decimal = of(0, 1_570_796_326_795);
const QUARTER_PI: Decimal = of(-1, 7_853_981_633_974);
const TWO_OVER_PI: Decimal = of(-1, 6_366_197_723_675);
const FOUR_OVER_PI: Decimal = of(0, 1_273_239_544_735);

/// Chebyshev series; the first coefficient is the full one.
const LN: [Decimal; 18] = [
    of(-1, 7_529_056_258_384), of(-1, 3_431_457_505_076), below(-2, 2_943_725_152_286), of(-3, 3_367_089_255_564),
    below(-4, 4_332_758_886_100), of(-5, 5_947_071_199_000), below(-6, 8_502_967_541_000), of(-6, 1_250_467_362_000),
    below(-7, 1_877_279_960_000), of(-8, 2_863_025_100_000), below(-9, 4_420_957_000_000), of(-10, 6_895_600_000_000),
    below(-10, 1_084_510_000_000), of(-11, 1_717_600_000_000), below(-12, 2_736_000_000_000), of(-13, 4_380_000_000_000),
    below(-14, 7_000_000_000_000), of(-14, 1_100_000_000_000),
];
const EXP: [Decimal; 11] = [
    of(0, 1_456_999_875_013), below(-1, 2_487_624_339_052), of(-2, 2_144_655_599_484), below(-3, 1_235_714_081_998),
    of(-5, 5_345_305_817_900), below(-6, 1_850_690_714_000), of(-8, 5_341_187_700_000), below(-9, 1_321_516_000_000),
    of(-11, 2_861_300_000_000), below(-13, 5_510_000_000_000), of(-14, 1_000_000_000_000),
];
const ARCSINE: [Decimal; 16] = [
    of(0, 1_486_666_493_287), of(-2, 3_885_303_371_652), of(-3, 2_885_441_422_084), of(-4, 2_884_218_334_480),
    of(-5, 3_322_367_192_800), of(-6, 4_158_477_878_000), of(-7, 5_496_504_530_000), of(-8, 7_550_078_400_000),
    of(-8, 1_067_193_800_000), of(-9, 1_542_180_000_000), of(-10, 2_268_110_000_000), of(-11, 3_383_900_000_000),
    of(-12, 5_109_000_000_000), of(-13, 7_790_000_000_000), of(-13, 1_200_000_000_000), of(-14, 1_900_000_000_000),
];
const ARCTANGENT: [Decimal; 17] = [
    of(0, 1_762_747_174_039), below(-1, 1_058_929_245_467), of(-2, 1_113_584_205_940), below(-3, 1_381_195_003_600),
    of(-4, 1_857_429_742_790), below(-5, 2_621_519_611_300), of(-6, 3_821_036_594_000), below(-7, 5_699_186_170_000),
    of(-8, 8_648_877_900_000), below(-8, 1_330_338_400_000), of(-9, 2_068_506_000_000), below(-10, 3_244_860_000_000),
    of(-11, 5_128_000_000_000), below(-12, 8_155_000_000_000), of(-12, 1_304_000_000_000), below(-13, 2_090_000_000_000),
    of(-14, 3_400_000_000_000),
];

/// A series' sum for `x` from -1 to 1.
fn series(x: Decimal, terms: &[Decimal]) -> Option<Decimal> {
    let twice = x.twice()?;
    let (mut last, mut sum) = (Decimal::ZERO, *terms.last()?);
    let mut before = last;
    for &term in terms.iter().rev().skip(1) {
        before = last;
        last = sum;
        sum = twice.times(last)?.plus(term)?.minus(before)?;
    }
    sum.minus(before)?.half()
}

/// The tangent of half an angle is `angle` over the first number returned,
/// less the second (the angle's square) added in: a continued fraction.
fn half_tangent(angle: Decimal) -> Option<(Decimal, Decimal)> {
    let square = angle.times(angle)?.negated();
    let below = (1..=5).rev().try_fold(Decimal::whole_number(22), |under, step| {
        square.over(under)?.plus(Decimal::whole_number(step * 4 - 2))
    })?;
    Some((below, square))
}

impl Decimal {
    pub const ZERO: Decimal = of(0, 0);
    pub const PI: Decimal = of(0, 3_141_592_653_590);

    /// The number with these thirteen digits, or 0.
    pub fn new(negative: bool, exponent: i32, digits: u64) -> Decimal {
        if digits < LEAST { Decimal::ZERO } else { Decimal { negative, exponent, digits: digits.min(FULL - 1) } }
    }

    pub fn whole_number(n: i32) -> Decimal {
        let size = u64::from(n.unsigned_abs());
        match size.checked_ilog10() {
            None => Decimal::ZERO,
            Some(tens) => Decimal { negative: n < 0, exponent: tens as i32, digits: size * 10_u64.pow(12 - tens) },
        }
    }

    /// A number whose digits and exponent are in range already or not.
    fn checked(negative: bool, exponent: i32, digits: u64) -> Option<Decimal> {
        (-512..=511).contains(&exponent).then_some(Decimal { negative, exponent, digits })
    }

    /// A number of fourteen digits or fewer, rounded to thirteen.
    fn rounded(negative: bool, exponent: i32, digits: u64) -> Option<Decimal> {
        if digits < FULL {
            Decimal::checked(negative, exponent, digits)
        } else {
            Decimal::checked(negative, exponent + 1, (digits + 5) / 10)
        }
    }

    /// The number that text such as `12.5E-3` gives, digits after the
    /// thirteenth left out, and how much of the text it takes.
    pub fn read(text: &[u8]) -> Option<(Decimal, usize)> {
        let (mut digits, mut count, mut exponent, mut point) = (0, 0, -1, false);
        let (mut at, mut any) = (0, false);
        while let Some(&c) = text.get(at) {
            match c {
                b'0'..=b'9' => {
                    any = true;
                    if count > 0 || c != b'0' {
                        if count < DIGITS {
                            digits = digits * 10 + u64::from(c - b'0');
                            count += 1;
                        }
                        exponent += i32::from(!point);
                    } else {
                        exponent -= i32::from(point);
                    }
                }
                b'.' if !point => point = true,
                _ => break,
            }
            at += 1;
        }
        if !any {
            return None;
        }
        if let Some(b'E' | b'e') = text.get(at) {
            let sign = text.get(at + 1).filter(|c| matches!(c, b'+' | b'-'));
            let from = at + 1 + usize::from(sign.is_some());
            let power = text[from..].iter().take_while(|c| c.is_ascii_digit());
            let len = power.clone().count();
            let size = power.fold(0_i32, |n, c| n.saturating_mul(10).saturating_add(i32::from(c - b'0')));
            exponent = exponent.saturating_add(if sign == Some(&b'-') { -size } else { size });
            at = from + len;
        }
        if digits == 0 {
            return Some((Decimal::ZERO, at));
        }
        let digits = digits * 10_u64.pow((DIGITS - count) as u32);
        Some((Decimal::checked(false, exponent, digits)?, at))
    }

    pub fn is_zero(self) -> bool {
        self.digits == 0
    }

    pub fn is_negative(self) -> bool {
        self.negative
    }

    /// The power of ten of the first digit.
    pub fn exponent(self) -> i32 {
        self.exponent
    }

    /// All thirteen digits.
    pub fn digits(self) -> [u8; DIGITS] {
        let mut rest = self.digits;
        let mut digits = [0; DIGITS];
        for digit in digits.iter_mut().rev() {
            *digit = (rest % 10) as u8;
            rest /= 10;
        }
        digits
    }

    /// `first` times ten to the power of `exponent`.
    pub fn digit(first: u8, exponent: i32) -> Option<Decimal> {
        Decimal::checked(false, exponent, u64::from(first) * LEAST)
    }

    pub fn negated(self) -> Decimal {
        Decimal { negative: !self.negative && !self.is_zero(), ..self }
    }

    pub fn size(self) -> Decimal {
        Decimal { negative: false, ..self }
    }

    pub fn against(self, other: Decimal) -> Ordering {
        let rank = |n: Decimal| if n.is_zero() { 0 } else if n.negative { -1 } else { 1 };
        let sizes = (self.exponent, self.digits).cmp(&(other.exponent, other.digits));
        rank(self).cmp(&rank(other)).then(match rank(self) {
            0 => Ordering::Equal,
            1 => sizes,
            _ => sizes.reverse(),
        })
    }

    fn exceeds(self, other: Decimal) -> bool {
        self.against(other) == Ordering::Greater
    }

    /// The smaller number is cut to the larger one's thirteen digits.
    pub fn plus(self, other: Decimal) -> Option<Decimal> {
        if other.is_zero() {
            return Some(self);
        }
        if self.is_zero() {
            return Some(other);
        }
        let (large, small) = if self.exponent < other.exponent { (other, self) } else { (self, other) };
        let apart = (large.exponent - small.exponent) as u32;
        let small = Decimal { digits: if apart < 13 { small.digits / 10_u64.pow(apart) } else { 0 }, ..small };
        if large.negative == small.negative {
            return Decimal::rounded(large.negative, large.exponent, large.digits + small.digits);
        }
        let mut digits = large.digits.abs_diff(small.digits);
        if digits == 0 {
            return Some(Decimal::ZERO);
        }
        let mut exponent = large.exponent;
        while digits < LEAST {
            digits *= 10;
            exponent -= 1;
        }
        Decimal::checked(if large.digits > small.digits { large.negative } else { small.negative }, exponent, digits)
    }

    pub fn minus(self, other: Decimal) -> Option<Decimal> {
        self.plus(other.negated())
    }

    pub fn times(self, other: Decimal) -> Option<Decimal> {
        if self.is_zero() || other.is_zero() {
            return Some(Decimal::ZERO);
        }
        let product = u128::from(self.digits) * u128::from(other.digits);
        let digits = (product + u128::from(LEAST / 2)) / u128::from(LEAST);
        Decimal::rounded(self.negative != other.negative, self.exponent + other.exponent, digits as u64)
    }

    pub fn over(self, other: Decimal) -> Option<Decimal> {
        if other.is_zero() {
            return None;
        }
        if self.is_zero() {
            return Some(Decimal::ZERO);
        }
        let less = self.digits < other.digits;
        let scale = u128::from(if less { FULL * 10 } else { FULL });
        let digits = u128::from(self.digits) * scale / u128::from(other.digits);
        let exponent = self.exponent - other.exponent - i32::from(less);
        Decimal::rounded(self.negative != other.negative, exponent - 1, digits as u64)
    }

    fn twice(self) -> Option<Decimal> {
        self.plus(self)
    }

    fn half(self) -> Option<Decimal> {
        let digits = self.digits / 2;
        if self.is_zero() || digits >= LEAST {
            return Some(Decimal { digits, ..self });
        }
        Decimal::checked(self.negative, self.exponent - 1, digits * 10 + self.digits % 2 * 5)
    }

    /// The number without what stands behind its point.
    pub fn whole(self) -> Decimal {
        match self.exponent {
            i32::MIN..=-1 => Decimal::ZERO,
            0..=11 => {
                let unit = 10_u64.pow(12 - self.exponent as u32);
                Decimal { digits: self.digits / unit * unit, ..self }
            }
            12.. => self,
        }
    }

    fn floor(self) -> Option<Decimal> {
        let whole = self.whole();
        if self.negative && whole != self { whole.minus(ONE) } else { Some(whole) }
    }

    /// The nearest whole number, halves away from zero.
    pub fn nearest(self) -> Option<i32> {
        let size = match self.exponent {
            i32::MIN..=-2 => 0,
            -1 => i64::from(self.digits >= 5 * LEAST),
            0..=9 => {
                let unit = 10_u64.pow(12 - self.exponent as u32);
                ((self.digits + unit / 2) / unit) as i64
            }
            10.. => return None,
        };
        i32::try_from(if self.negative { -size } else { size }).ok()
    }

    /// The number with `kept` digits, from half up.
    fn cut(self, kept: u32) -> Option<Decimal> {
        let unit = 10_u64.pow(DIGITS as u32 - kept);
        let half = Decimal::checked(self.negative, self.exponent - kept as i32, 5 * LEAST);
        match half {
            Some(half) if !self.is_zero() => {
                let sum = self.plus(half)?;
                Some(Decimal { digits: sum.digits / unit * unit, ..sum })
            }
            _ => Some(self),
        }
    }

    pub fn ln(self) -> Option<Decimal> {
        if self.negative || self.is_zero() {
            return None;
        }
        let first = Decimal { exponent: 0, ..self };
        let tens = Decimal::whole_number(self.exponent).times(LN_10)?;
        let (rest, more) = match first.digits / LEAST {
            1 => (first.twice()?, tens),
            2 | 3 => (first, tens.plus(LN_2)?),
            4..=7 => (first.half()?, tens.plus(LN_4)?),
            _ => (first.half()?.half()?, tens.plus(LN_8)?),
        };
        if rest == TWO { Some(more) } else { series(rest.minus(THREE)?, &LN)?.plus(more) }
    }

    pub fn exp(self) -> Option<Decimal> {
        let power = self.times(LOG10_E)?;
        let tens = power.floor()?.nearest()? + 1;
        let twos = Decimal::whole_number(tens).minus(power)?.times(LOG2_10)?.negated();
        let doubled = twos.floor()?.nearest()? + 1;
        let rest = Decimal::whole_number(doubled).minus(twos)?;
        let mut result = series(rest.twice()?.minus(ONE)?, &EXP)?;
        for _ in 0..doubled.unsigned_abs() {
            result = if doubled < 0 { result.half()? } else { result.twice()? };
        }
        Decimal::checked(result.negative, result.exponent + tens, result.digits)
    }

    pub fn power(self, exponent: Decimal) -> Option<Decimal> {
        if exponent.is_zero() {
            return Some(ONE);
        }
        if self.is_zero() {
            return Some(Decimal::ZERO);
        }
        if exponent.whole() != exponent {
            return self.ln()?.times(exponent)?.exp();
        }
        let count = exponent.nearest()?;
        if count.unsigned_abs() > 15 {
            let size = self.size().ln()?.times(exponent)?.exp()?;
            return Some(if self.negative && count % 2 != 0 { size.negated() } else { size });
        }
        let product = (1..count.unsigned_abs()).try_fold(self, |product, _| product.times(self))?;
        if count < 0 { ONE.over(product) } else { Some(product) }
    }

    pub fn sqrt(self) -> Option<Decimal> {
        if self.negative {
            return None;
        }
        if self.is_zero() {
            return Some(self);
        }
        if self.exponent < 0 {
            return self.ln()?.over(TWO)?.exp();
        }
        let first = (self.digits / LEAST) as f64 + 0.5;
        let start = if self.exponent % 2 == 0 { first } else { first * 10.0 }.sqrt();
        let start = of(self.exponent / 2, (start * 10_000.0) as u64 * (LEAST / 10_000));
        (0..4).try_fold(start, |root, _| self.over(root)?.plus(root)?.half())
    }

    /// The sine of `self` right angles, up to one.
    fn sine_of_turn(self) -> Option<Decimal> {
        let angle = self.times(HALF_PI)?;
        let (below, square) = half_tangent(angle)?;
        let all = below.times(below)?.minus(square)?;
        angle.times(below)?.twice()?.over(all)?.cut(11)
    }

    fn cosine_of_turn(self) -> Option<Decimal> {
        let (below, square) = half_tangent(self.times(HALF_PI)?)?;
        let all = below.times(below)?;
        all.plus(square)?.over(all.minus(square)?)?.cut(11)
    }

    /// The sine of right angles from -1 to 3.
    fn sine_of_turns(self) -> Option<Decimal> {
        let turn = if self.exceeds(ONE) { TWO.minus(self)? } else { self };
        if turn.exceeds(HALF) {
            ONE.minus(turn)?.cosine_of_turn()
        } else if HALF.negated().exceeds(turn) {
            Some(turn.plus(ONE)?.cosine_of_turn()?.negated())
        } else {
            turn.sine_of_turn()
        }
    }

    /// Right angles, or halves of them, less every four, from -1 to 3.
    fn turns(self, unit: Decimal, ahead: Decimal) -> Option<Decimal> {
        let turns = self.times(unit)?.cut(12)?;
        turns.minus(turns.plus(ahead)?.half()?.half()?.floor()?.twice()?.twice()?)
    }

    pub fn sin(self) -> Option<Decimal> {
        match self.exponent {
            12.. => None,
            i32::MIN..=-7 => Some(self),
            _ => self.turns(TWO_OVER_PI, ONE)?.sine_of_turns(),
        }
    }

    pub fn cos(self) -> Option<Decimal> {
        match self.exponent {
            12.. => None,
            i32::MIN..=-7 => Some(ONE),
            _ => ONE.minus(self.turns(TWO_OVER_PI, TWO)?)?.sine_of_turns(),
        }
    }

    pub fn tan(self) -> Option<Decimal> {
        match self.exponent {
            12.. => return None,
            i32::MIN..=-7 => return Some(self),
            _ => {}
        }
        let turns = self.turns(FOUR_OVER_PI, ONE)?;
        let over = turns.exceeds(ONE);
        let angle = if over { TWO.minus(turns)? } else { turns }.times(QUARTER_PI)?;
        let (below, square) = half_tangent(angle)?;
        let all = below.times(below)?.plus(square)?;
        let tangent = angle.times(below)?.twice()?.over(all)?.cut(11)?;
        if over { ONE.over(tangent)?.cut(11) } else { Some(tangent) }
    }

    pub fn arcsine(self) -> Option<Decimal> {
        const FROM: Decimal = of(-1, 7 * LEAST);
        const TO: Decimal = of(-1, 9_800_000_000_000);
        if self.exponent < -6 || self.is_zero() {
            return Some(self);
        }
        let size = self.size();
        if size.exceeds(ONE) {
            return None;
        }
        if size.exceeds(FROM) && TO.exceeds(size) {
            return self.arcsine_by_halves();
        }
        let square = self.times(self)?.twice()?;
        if !square.exceeds(ONE) {
            return self.times(SQRT_2)?.times(series(square.twice()?.minus(ONE)?, &ARCSINE)?)?.cut(11);
        }
        let rest = series(THREE.minus(square.twice()?)?, &ARCSINE)?;
        let size = HALF_PI.minus(TWO.minus(square)?.sqrt()?.times(rest)?)?;
        Decimal { negative: self.negative, ..size }.cut(11)
    }

    /// The angle's double is folded back again and again; the sign of each
    /// cosine is a binary digit of the angle.
    fn arcsine_by_halves(self) -> Option<Decimal> {
        let (mut cosine, mut step, mut angle) = (self, ONE, Decimal::ZERO);
        for _ in 0..=40 {
            step = step.half()?;
            let square = cosine.times(cosine)?.twice()?;
            if cosine.negative {
                cosine = ONE.minus(square)?;
                angle = angle.plus(step)?;
            } else {
                cosine = square.minus(ONE)?;
            }
        }
        HALF_PI.minus(Decimal::PI.times(angle)?)?.cut(11)
    }

    pub fn arccosine(self) -> Option<Decimal> {
        HALF_PI.minus(self.arcsine()?)?.cut(11)
    }

    pub fn arctangent(self) -> Option<Decimal> {
        if self.exponent < -6 || self.is_zero() {
            return Some(self);
        }
        let large = self.size().exceeds(ONE);
        let tangent = if large { ONE.over(self)? } else { self };
        let square = tangent.times(tangent)?.twice()?.minus(ONE)?;
        let angle = tangent.times(series(square, &ARCTANGENT)?)?;
        match (large, self.negative) {
            (false, _) => angle,
            (true, false) => HALF_PI.minus(angle)?,
            (true, true) => HALF_PI.negated().minus(angle)?,
        }.cut(11)
    }
}
