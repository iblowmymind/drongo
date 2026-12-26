//! The brackets, roots, sums and integrals of an equation: one character
//! while they are small, and several set together when they are high or wide.
use super::super::screen_font::{Face, ScreenFonts};

/// What a symbol is, by its number in an equation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Symbol {
    /// An integral, a contour integral or a slashed one.
    Integral(Mark),
    Product,
    Sum,
    Root,
    /// One that stands at the left or right, by its place in [`UPRIGHT`].
    Upright(usize),
    /// One that lies above or below, by its place in [`LYING`].
    Lying(usize),
    /// A rule across or down.
    Across,
    Down,
}

/// What an integral has at its middle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mark {
    None,
    Ring,
    Slash,
}

impl Symbol {
    pub fn numbered(number: u16) -> Option<Symbol> {
        Some(match number {
            1 => Symbol::Integral(Mark::None),
            2 => Symbol::Integral(Mark::Ring),
            3 => Symbol::Integral(Mark::Slash),
            4 => Symbol::Product,
            5 => Symbol::Sum,
            6 => Symbol::Root,
            7..=14 => Symbol::Upright(usize::from(number) - 7),
            15..=22 => Symbol::Lying(usize::from(number) - 15),
            23 => Symbol::Across,
            24 => Symbol::Down,
            _ => return None,
        })
    }

    fn code(self) -> u16 {
        match self {
            Symbol::Integral(Mark::None) => 0xEF75,
            Symbol::Integral(Mark::Ring) => 0xEF76,
            Symbol::Integral(Mark::Slash) => 0xEB69,
            Symbol::Product => 0xEB66,
            Symbol::Sum => 0xEB67,
            Symbol::Root => 0xEF7C,
            Symbol::Upright(n) => [0x7B, 0x7D, 0x5B, 0x5D, 0xEF32, 0xEF33, 0x28, 0x29][n],
            Symbol::Lying(n) => [0x2F33, 0x2F34, 0x2F31, 0x2F32, 0x2FA1, 0x2FA2, 0x2F2D, 0x2F36][n],
            Symbol::Across | Symbol::Down => 0,
        }
    }

    /// How the symbol is put together when it is large. Two have no pieces.
    fn made(self) -> Option<Made> {
        const BRACE: [(i32, i32); 4] = [(9, 314), (18, 643), (9, 314), (4, 118)];
        const BRACKET: [(i32, i32); 4] = [(18, 643), (6, 220), (18, 643), (6, 220)];
        const PARENTHESIS: [(i32, i32); 4] = [(18, 643), (7, 228), (18, 643), (7, 228)];
        const LYING_BRACE: [(i32, i32); 4] = [(9, 322), (19, 643), (9, 322), (4, 110)];
        const LYING_BRACKET: [(i32, i32); 4] = [(18, 635), (6, 211), (18, 635), (6, 211)];
        const LYING_PARENTHESIS: [(i32, i32); 4] = [(18, 635), (7, 220), (18, 635), (7, 220)];
        let made = |base, step, base_micas, step_micas, thick, codes, steps| Some(Made { base, step, base_micas, step_micas, thick, codes, steps });
        match self {
            Symbol::Integral(_) => made(48, 24, 1665, 854, (12, 423), [0xEEED, 0xEEEF, 0xEEEE, 0xEEEF], [(24, 854); 4]),
            Symbol::Root => made(25, 7, 880, 237, (7, 220), [0x22F7, 0x22F7, 0x22F6, 0x22F7], [(7, 237), (7, 237), (18, 643), (7, 237)]),
            Symbol::Upright(0) => made(36, 4, 1301, 118, (6, 195), [0xEBEE, 0xEBEF, 0xEBF0, 0xEBF1], BRACE),
            Symbol::Upright(1) => made(36, 4, 1301, 118, (6, 195), [0xEBF2, 0xEBF3, 0xEBF4, 0xEBF5], BRACE),
            Symbol::Upright(2) => made(42, 6, 1506, 220, (3, 119), [0xEBFB, 0x22DB, 0xEBFC, 0x22DB], BRACKET),
            Symbol::Upright(3) => made(42, 6, 1506, 220, (3, 119), [0xEBFD, 0x22DC, 0xEBFE, 0x22DC], BRACKET),
            Symbol::Upright(6) => made(43, 7, 1514, 228, (6, 195), [0x22E0, 0x22E1, 0x22E2, 0x22E1], PARENTHESIS),
            Symbol::Upright(7) => made(43, 7, 1514, 228, (6, 195), [0x22E4, 0x22E5, 0x22E6, 0x22E5], PARENTHESIS),
            Symbol::Lying(0) => made(37, 4, 1287, 110, (6, 203), [0x2FAF, 0x2FB1, 0x2FB2, 0x2FB0], LYING_BRACE),
            Symbol::Lying(1) => made(37, 4, 1287, 110, (6, 203), [0x2FB3, 0x2FB4, 0x2FB5, 0x2FB6], LYING_BRACE),
            Symbol::Lying(2) => made(42, 6, 1481, 212, (6, 203), [0x2FA9, 0x2FAA, 0x2FAB, 0x2FAA], LYING_BRACKET),
            Symbol::Lying(3) => made(42, 6, 1481, 212, (6, 203), [0x2FAC, 0x2FAD, 0x2FAE, 0x2FAD], LYING_BRACKET),
            Symbol::Lying(6) => made(43, 7, 1490, 220, (6, 203), [0x2FA3, 0x2FA4, 0x2FA5, 0x2FA4], LYING_PARENTHESIS),
            Symbol::Lying(7) => made(43, 7, 1490, 220, (6, 203), [0x2FA6, 0x2FA7, 0x2FA8, 0x2FA7], LYING_PARENTHESIS),
            Symbol::Product | Symbol::Sum | Symbol::Upright(_) | Symbol::Lying(_) | Symbol::Across | Symbol::Down => None,
        }
    }

    fn has_middle(self) -> bool {
        matches!(self, Symbol::Upright(0 | 1) | Symbol::Lying(0 | 1))
    }
}

/// A large symbol: its least length and what each further piece adds, in
/// pixels and micas, how thick it is, and the characters of its first,
/// middle, last and other pieces with the length of each.
struct Made {
    base: i32,
    step: i32,
    base_micas: i32,
    step_micas: i32,
    thick: (i32, i32),
    codes: [u16; 4],
    steps: [(i32, i32); 4],
}

/// How large a symbol is, in pixels and in micas, and what it is drawn with.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Measure {
    pub symbol: Symbol,
    pub width: i32,
    pub height: i32,
    pub across: i32,
    pub down: i32,
    pub face: Face,
}

/// The largest that is one character, in points.
const SINGLE: i32 = 36;
/// Nothing is higher or wider, in micas. It is more than any paper is.
const LARGEST: i32 = 1 << 17;
/// How thick a rule is, by its weight.
pub(crate) const RULES: [i32; 4] = [35, 70, 106, 141];
const CLASSIC: u16 = 1;
const LARGE: u16 = 216;
const LARGER: u16 = 217;

fn points(micas: i32) -> i32 {
    ((i64::from(micas) * 1024 + 18062) / 36124) as i32
}

fn micas(points: i32) -> i32 {
    ((i64::from(points) * 36124 + 512) / 1024) as i32
}

/// How many micas a pixel is for equations.
pub(crate) const MICAS: i32 = 35;

/// How many pixels some micas are, rounded away from none.
pub(crate) fn pixels(micas: i32) -> i32 {
    micas.signum() * parts(micas.abs(), MICAS)
}

/// A division rounded up.
fn parts(of: i32, by: i32) -> i32 {
    (of + by - 1) / by
}

impl Measure {
    /// A symbol for something that is `length` micas high, or wide.
    pub fn new(symbol: Symbol, length: i32, weight: u16, fonts: &ScreenFonts) -> Measure {
        let length = length.clamp(0, LARGEST);
        let rule = RULES[usize::from(weight & 3)];
        let points = points(length);
        let measure = |face, width, height, across, down| Measure { symbol, width, height, across, down, face };
        // The sums and integrals there are pictures of: two sizes.
        let picture = |sizes: [(i32, i32, i32, i32); 2]| {
            let larger = sizes[0].1 < points.clamp(6, SINGLE);
            let (width, height, across, down) = sizes[usize::from(larger)];
            measure(Face::symbols(10, if larger { LARGER } else { LARGE }), width, height, across, down)
        };
        match symbol {
            Symbol::Across => return measure(Face::symbols(10, CLASSIC), pixels(length), pixels(rule), length, rule),
            Symbol::Down => return measure(Face::symbols(10, CLASSIC), pixels(rule), pixels(length), rule, length),
            Symbol::Product => return picture([(9, 10, 331, 356), (14, 14, 475, 500)]),
            Symbol::Sum => return picture([(8, 10, 297, 356), (14, 14, 415, 500)]),
            Symbol::Integral(_) if points <= SINGLE => return picture([(6, 11, 195, 398), (9, 22, 322, 788)]),
            Symbol::Integral(_) | Symbol::Root | Symbol::Upright(_) | Symbol::Lying(_) => {}
        }
        if let (true, Some(made)) = (points > SINGLE, symbol.made()) {
            return measure_large(symbol, length, points, &made);
        }
        let (size, family) = match points {
            ..=12 => (points.max(6), 212),
            13 | 14 => (14, 213),
            15..=18 => (18, 213),
            19..=24 => (24, 214),
            25..=30 => (30, 215),
            _ => (36, 215),
        };
        let face = Face::symbols(size as u8, family);
        match fonts.glyph(face, symbol.code()) {
            Some(glyph) => measure(face, glyph.columns().len() as i32, glyph.height, glyph.mica, micas(glyph.height)),
            None => measure(face, 0, 0, 0, 0),
        }
    }

    /// The characters it is drawn with, and where from its corner in pixels.
    pub fn pieces(&self) -> Vec<(u16, i32, i32)> {
        let lying = matches!(self.symbol, Symbol::Lying(_));
        let length = if lying { self.width } else { self.height };
        let made = match self.symbol {
            Symbol::Across | Symbol::Down => return Vec::new(),
            Symbol::Product | Symbol::Sum => return vec![(self.symbol.code(), 0, -8)],
            Symbol::Integral(_) | Symbol::Root | Symbol::Upright(_) | Symbol::Lying(_) => match self.symbol.made() {
                Some(made) if length > SINGLE => made,
                _ => return vec![(self.symbol.code(), 0, 0)],
            },
        };
        let count = self.least_pieces() + (length - made.base) / made.step;
        let mut along = 0;
        (1..=count)
            .map(|n| {
                let part = if n == 1 {
                    0
                } else if n == count {
                    2
                } else if n == count / 2 + 1 {
                    1
                } else {
                    3
                };
                let at = along;
                along += made.steps[part].0;
                // A character begins above what it shows.
                let above = match self.symbol {
                    Symbol::Lying(_) => 0,
                    Symbol::Integral(_) => [1, 1, 0, 1][part],
                    _ => 18 - made.steps[part].0,
                };
                if lying { (made.codes[part], at, 0) } else { (made.codes[part], 0, at - above) }
            })
            .collect()
    }

    /// The characters it is printed with, and where each stands from its
    /// corner in micas.
    pub fn printed(&self) -> Vec<(u16, i32, i32)> {
        let lying = matches!(self.symbol, Symbol::Lying(_));
        let bottom = self.down - 1;
        let made = match self.symbol.made() {
            Some(made) if points(if lying { self.across } else { self.down }) > SINGLE + 1 => made,
            _ => return vec![(self.symbol.code(), 0, bottom)],
        };
        let integral = matches!(self.symbol, Symbol::Integral(_));
        let count = self.least_pieces() + (if lying { self.across } else { self.down } - made.base_micas) / made.step_micas;
        // An upright one is put together from below.
        let (mut x, mut y) = (0, if integral { bottom - 282 } else { bottom });
        (1..=count)
            .map(|n| {
                let part = match n {
                    1 if lying => 0,
                    1 => 2,
                    n if n == count => if lying { 2 } else { 0 },
                    n if n == count / 2 + 1 => 1,
                    _ => 3,
                };
                if integral {
                    y += [9, 9, 34, 9][part];
                }
                let piece = (made.codes[part], x, y);
                if lying {
                    x += made.steps[part].1;
                } else {
                    y -= made.steps[part].1;
                }
                piece
            })
            .collect()
    }

    /// How many pieces the smallest large one has.
    fn least_pieces(&self) -> i32 {
        if matches!(self.symbol, Symbol::Integral(_) | Symbol::Root) { 2 } else { 3 }
    }

    /// What a large integral has at its middle: how far it reaches.
    pub fn mark(&self) -> Option<(Mark, i32)> {
        let Symbol::Integral(mark) = self.symbol else { return None };
        let large = mark != Mark::None && self.height > SINGLE;
        large.then(|| (mark, [6, 8, 10, 12][across_for(2 + (self.height - 48) / 24)]))
    }

    /// The same on paper, in micas.
    pub fn printed_mark(&self) -> Option<(Mark, i32)> {
        let Symbol::Integral(mark) = self.symbol else { return None };
        let large = mark != Mark::None && points(self.down) > SINGLE + 1;
        large.then(|| (mark, [212, 282, 353, 423][across_for(2 + (self.down - 1665) / 854)]))
    }
}

/// Which size of mark goes with an integral of so many pieces.
fn across_for(pieces: i32) -> usize {
    match pieces {
        ..=3 => 0,
        4..=7 => 1,
        8..=11 => 2,
        _ => 3,
    }
}

/// How large a symbol of several pieces is. Its last piece is left out of
/// the micas where the pixels take less than they do.
fn measure_large(symbol: Symbol, length: i32, points: i32, made: &Made) -> Measure {
    let further = |over: i32, step: i32| if over <= 0 { 0 } else { parts(over, step) };
    let mut pixels = further(points - made.base, made.step);
    // One in pixels alone has no more in micas either.
    let mut longer = if pixels == 0 { 0 } else { further(length - made.base_micas, made.step_micas) };
    let pair = symbol.has_middle();
    if pair {
        pixels += pixels & 1;
        longer += longer & 1;
    }
    let integral = matches!(symbol, Symbol::Integral(_));
    if integral {
        pixels = longer;
    }
    let shown = pixels * made.step + made.base;
    let mut micas_long = longer * made.step_micas + made.base_micas;
    if !integral && micas(shown) < micas_long {
        micas_long -= match (pair, longer) {
            (true, 2..) => 2 * made.step_micas,
            (false, 1..) => made.step_micas,
            _ => 0,
        };
    }
    let face = if integral { Face::symbols(24, CLASSIC) } else { Face::symbols(10, LARGE) };
    let (thick, thick_micas) = made.thick;
    let (width, height, across, down) = if matches!(symbol, Symbol::Lying(_)) { (shown, thick, micas_long, thick_micas) } else { (thick, shown, thick_micas, micas_long) };
    Measure { symbol, width, height, across, down, face }
}
