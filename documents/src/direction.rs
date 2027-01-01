//! The order of Arabic and Hebrew, which are written from right to left, and
//! of the numbers and the other languages among them.

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum Direction {
    #[default]
    Right,
    Left,
}

/// What a character is to the order of a line.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    /// A letter written from left to right.
    Right,
    /// One written from right to left.
    Left,
    ArabicDigit,
    Digit,
    Opening,
    Closing,
    Symbol,
    /// A space or a sign that stands between two others.
    Between,
    /// Ends a part of a sentence.
    Stop,
    /// Stands in numbers as well.
    Point,
    /// A tab or the end of a line, which goes with the paragraph.
    Paragraph,
}

impl Kind {
    fn of(code: u16) -> Kind {
        match (code >> 8, code & 0xFF) {
            (0, 9 | 10 | 12 | 13 | 29 | 137 | 142 | 143) => Kind::Paragraph,
            (0, 32 | 42 | 43 | 45 | 47 | 60..=62 | 177 | 180 | 183 | 184) => Kind::Between,
            (0, 44 | 46) => Kind::Point,
            (0, 33 | 58 | 59 | 63) => Kind::Stop,
            (0, 35..=37 | 48..=57 | 135 | 162..=165 | 167 | 176 | 178 | 179 | 181 | 182 | 188..=190 | 209 | 220..=223) => Kind::Digit,
            (0, 40 | 91 | 123 | 169..=171) => Kind::Opening,
            (0, 41 | 93 | 125 | 185..=187) => Kind::Closing,
            (0, 34 | 39 | 64 | 124 | 172..=175 | 208 | 210..=213) => Kind::Symbol,
            (33, 33 | 62 | 98 | 101 | 102) => Kind::Between,
            (33, 34 | 35) => Kind::Stop,
            (33, 108 | 109) => Kind::Digit,
            (33, 76 | 86 | 88 | 90) => Kind::Opening,
            (33, 77 | 87 | 89 | 91) => Kind::Closing,
            (33, 66 | 68 | 69 | 103..=106 | 110 | 121..=126) => Kind::Symbol,
            (34, 41 | 43 | 44 | 61 | 62) => Kind::Digit,
            (34, 33..=40 | 42 | 46) => Kind::Symbol,
            (34, 45 | 58..=60) => Kind::Between,
            (47, 33 | 34) => Kind::Stop,
            (47, 38 | 39 | 63 | 92..=97 | 99..=101 | 126) => Kind::Between,
            (47, 40..=44 | 98) => Kind::Symbol,
            (47, 45 | 47 | 49 | 51 | 53 | 55 | 57 | 59 | 61 | 88 | 90) => Kind::Opening,
            (47, 46 | 48 | 50 | 52 | 54 | 56 | 58 | 60 | 62 | 89 | 91) => Kind::Closing,
            (47, 86 | 87) => Kind::Point,
            (116, 34..=47) => Kind::Stop,
            (224 | 225, 44) => Kind::Point,
            (224, 37 | 59 | 63) | (225, 59) => Kind::Stop,
            (224, 48..=57 | 117 | 118) | (245, 122..=126) => Kind::ArabicDigit,
            (224, 252) => Kind::Right,
            (225, 34 | 39) => Kind::Symbol,
            (225, 36) => Kind::Digit,
            (225, 45) => Kind::Between,
            (224 | 225 | 245 | 246, _) => Kind::Left,
            (238, 33..=36 | 45) => Kind::Between,
            (238, 44 | 46) => Kind::Digit,
            (238, 124 | 126) => Kind::Symbol,
            (239, 33..=38 | 44..=47 | 66..=71 | 113..=116 | 119..=121 | 125) => Kind::Between,
            (239, 64 | 65 | 124 | 161..=166 | 168 | 253 | 254) => Kind::Digit,
            (239, 40 | 42 | 50 | 54 | 56 | 58 | 176 | 178) => Kind::Opening,
            (239, 41 | 43 | 51 | 55 | 57 | 59 | 177 | 179) => Kind::Closing,
            (239, 39 | 48 | 49 | 52 | 53 | 60..=63 | 72..=112 | 117 | 118 | 122 | 123 | 126 | 167 | 169..=175 | 180..=252) => Kind::Symbol,
            (240, 225..=239) => Kind::Symbol,
            _ => Kind::Right,
        }
    }

    fn letter(self) -> Option<Direction> {
        match self {
            Kind::Right => Some(Direction::Right),
            Kind::Left => Some(Direction::Left),
            _ => None,
        }
    }

    fn is_number(self) -> bool {
        matches!(self, Kind::ArabicDigit | Kind::Digit)
    }

    /// The direction whose letters a number goes with.
    fn number(self) -> Option<Direction> {
        match self {
            Kind::ArabicDigit => Some(Direction::Left),
            Kind::Digit => Some(Direction::Right),
            _ => None,
        }
    }

    fn is_loose(self) -> bool {
        matches!(self, Kind::Opening | Kind::Closing | Kind::Symbol)
    }
}

fn kind_of(direction: Direction) -> Kind {
    match direction {
        Direction::Right => Kind::Right,
        Direction::Left => Kind::Left,
    }
}

/// Characters that stay together.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Run {
    len: usize,
    /// The text it belongs to.
    with: Direction,
    /// How it is written itself. Numbers always go from left to right.
    own: Direction,
}

/// What a line takes over from the one before it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct State {
    /// The direction of what came last.
    now: Direction,
    /// That of the last letter or number.
    letter: Direction,
    /// Whether the paragraph has had text from right to left.
    mixed: bool,
}

impl State {
    pub fn new(paragraph: Direction) -> State {
        State { now: paragraph, letter: paragraph, mixed: paragraph == Direction::Left }
    }
}

/// What follows characters that do not tell their direction themselves.
struct Following<'a> {
    kinds: &'a [Kind],
    paragraph: Direction,
}

impl Following<'_> {
    fn first(&self, is: impl Fn(Kind) -> bool) -> Kind {
        self.kinds.iter().copied().find(|&kind| is(kind)).unwrap_or(kind_of(self.paragraph))
    }

    fn letter(&self) -> Direction {
        self.first(|kind| kind.letter().is_some()).letter().unwrap_or(self.paragraph)
    }

    /// That of the next letter, or of a number that goes with the last one.
    fn letter_or_number(&self, last: Direction) -> Direction {
        let direction = |kind: Kind| kind.letter().or(kind.number().filter(|&number| number == last));
        direction(self.first(|kind| direction(kind).is_some())).unwrap_or(self.paragraph)
    }
}

/// The first run of a text that comes after a character of kind `before`.
fn run(kinds: &[Kind], before: Kind, state: State, paragraph: Direction) -> Run {
    let first = kinds[0];
    let same = kinds.iter().take_while(|&&kind| kind == first).count();
    let follow = |with: Direction, len| Run { len, with, own: with };
    if first == Kind::Paragraph {
        return follow(paragraph, 1);
    }
    if let Some(direction) = first.letter() {
        // Spaces between its words belong to it.
        let mut len = same;
        loop {
            let between = kinds[len..].iter().take_while(|&&kind| matches!(kind, Kind::Symbol | Kind::Between)).count();
            let more = kinds[len + between..].iter().take_while(|&&kind| kind == first).count();
            if more == 0 {
                return follow(direction, len);
            }
            len += between + more;
        }
    }
    let rest = &kinds[same..];
    let rest = &rest[..rest.iter().position(|&kind| kind == Kind::Paragraph).unwrap_or(rest.len())];
    let (with, is_number) = resolve(first, before, &Following { kinds: rest, paragraph }, state, paragraph);
    Run { len: same, with, own: if is_number { Direction::Right } else { with } }
}

/// The direction of characters of a kind that does not tell it, and if they are
/// part of a number.
fn resolve(kind: Kind, before: Kind, following: &Following<'_>, state: State, paragraph: Direction) -> (Direction, bool) {
    let next = following.kinds.first().copied().unwrap_or(kind_of(paragraph));
    match kind {
        Kind::Right | Kind::Left | Kind::Paragraph => (kind.letter().unwrap_or(paragraph), false),
        Kind::ArabicDigit | Kind::Digit => (if kind.number() == Some(state.letter) { state.letter } else { following.letter() }, true),
        Kind::Between => resolve(Kind::Symbol, before, following, state, paragraph),
        Kind::Point if before.is_number() && next.is_number() => resolve(before, before, following, state, paragraph),
        Kind::Point => resolve(Kind::Stop, before, following, state, paragraph),
        Kind::Stop => {
            if following.letter_or_number(state.letter) == state.letter {
                (state.letter, false)
            } else if (before.letter().is_some() || before.is_number()) && next.is_loose() {
                (state.now, before.is_number())
            } else {
                resolve(if paragraph == Direction::Right { Kind::Closing } else { Kind::Opening }, before, following, state, paragraph)
            }
        }
        Kind::Opening | Kind::Closing => {
            let next = following.first(|kind| !matches!(kind, Kind::Stop | Kind::Point));
            let toward = match next.number() {
                Some(number) if number == state.letter => Some(number),
                Some(_) => Some(following.letter()),
                None => next.letter(),
            };
            let with = match (before == Kind::Between, next == Kind::Between, kind) {
                (false, true, _) if state.now == paragraph => paragraph,
                (true, false, _) if toward == Some(paragraph) => paragraph,
                (false, true, Kind::Closing) | (true, false, Kind::Opening) => Direction::Right,
                (false, true, _) | (true, false, _) => Direction::Left,
                _ => return resolve(Kind::Symbol, before, following, state, paragraph),
            };
            (with, false)
        }
        // It goes with the paragraph, or with what comes next.
        Kind::Symbol if state.now == paragraph => (paragraph, false),
        Kind::Symbol => {
            let kinds = following.kinds;
            let Some(at) = kinds.iter().position(|kind| !matches!(kind, Kind::Symbol | Kind::Between)) else { return (paragraph, false) };
            let before = at.checked_sub(1).map_or(kind, |at| kinds[at]);
            let same = kinds[at..].iter().take_while(|&&kind| kind == kinds[at]).count();
            (resolve(kinds[at], before, &Following { kinds: &kinds[at + same..], paragraph }, state, paragraph).0, false)
        }
    }
}

/// Characters of a line that are written at once.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Piece {
    pub places: std::ops::Range<usize>,
    /// The direction of the text it belongs to, and its own.
    pub with: Direction,
    pub own: Direction,
}

/// The order of a line's characters, and what the next line takes over.
pub(super) struct Order {
    /// The characters' places in the text from left to right.
    pub shown: Vec<usize>,
    /// How many of them, at the left end of a line that goes from right to
    /// left, go from left to right.
    pub turned: usize,
    /// Its pieces in the order they are read.
    pub pieces: Vec<Piece>,
    pub state: State,
}

/// The order of the line that takes `line` of a text and shows it up to `end`.
/// Nothing if all of it goes from left to right.
pub(super) fn order(codes: &[u16], line: std::ops::Range<usize>, end: usize, paragraph: Direction, mut state: State) -> Option<Order> {
    // What comes before the first letter from right to left stays where it is.
    let begin = if state.mixed { line.start } else { line.clone().find(|&at| matches!(codes[at] >> 8, 0xE0 | 0xE1 | 0xF5 | 0xF6))? };
    state.mixed = true;
    let kinds: Vec<Kind> = codes[begin..].iter().map(|&code| Kind::of(code)).collect();
    let as_letter = |kind: Kind| if kind == Kind::Paragraph { kind_of(paragraph) } else { kind };
    let mut before = if begin > line.start { as_letter(Kind::of(codes[begin - 1])) } else { Kind::Between };
    let mut runs: Vec<(std::ops::Range<usize>, Run)> = Vec::new();
    if begin > line.start {
        runs.push((line.start..begin, Run { len: begin - line.start, with: Direction::Right, own: Direction::Right }));
    }
    let mut at = begin;
    while at < line.end {
        let run = run(&kinds[at - begin..], before, state, paragraph);
        let end = (at + run.len).min(line.end);
        runs.push((at..end, run));
        let kind = kinds[at - begin];
        state.now = run.with;
        if kind.letter().is_some() || kind.is_number() {
            state.letter = run.with;
        }
        before = as_letter(kinds[end - 1 - begin]);
        at = end;
    }
    for (places, _) in &mut runs {
        *places = places.start.min(end)..places.end.min(end);
    }
    runs.retain(|(places, _)| !places.is_empty());
    let mut shown = Vec::with_capacity(line.len());
    for parts in runs.chunk_by(|a, b| a.1.with == b.1.with) {
        let part = match parts[0].1.with {
            Direction::Right => parts.iter().flat_map(|(places, _)| places.clone()).collect(),
            Direction::Left => backward(parts),
        };
        match paragraph {
            Direction::Right => shown.extend(part),
            Direction::Left => shown.splice(0..0, part).for_each(drop),
        }
    }
    let turned = match paragraph {
        Direction::Right => 0,
        Direction::Left => {
            let last = runs.last().map(|(_, run)| run.with);
            runs.iter().rev().take_while(|(_, run)| run.own == Direction::Right && Some(run.with) == last).map(|(places, _)| places.len()).sum()
        }
    };
    let is_tab = |places: &std::ops::Range<usize>| codes.get(places.start).is_some_and(|&code| Kind::of(code) == Kind::Paragraph);
    let pieces = runs.chunk_by(|a, b| a.1.with == b.1.with && a.1.own == b.1.own && !is_tab(&a.0) && !is_tab(&b.0)).filter_map(|parts| {
        let (first, last) = (parts.first()?, parts.last()?);
        Some(Piece { places: first.0.start..last.0.end, with: first.1.with, own: first.1.own })
    }).collect();
    Some(Order { shown, turned, pieces, state })
}

/// Runs that go with text from right to left. Numbers right after one another
/// stay in their order.
fn backward(parts: &[(std::ops::Range<usize>, Run)]) -> Vec<usize> {
    parts.chunk_by(|a, b| a.1.own == Direction::Right && b.1.own == Direction::Right).rev().flat_map(|parts| -> Vec<usize> {
        let places = parts.iter().flat_map(|(places, _)| places.clone());
        match parts[0].1.own {
            Direction::Right => places.collect(),
            Direction::Left => places.rev().collect(),
        }
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line as it is shown. Capitals stand for letters from right to left.
    fn shown(text: &str, paragraph: Direction) -> String {
        let codes: Vec<u16> = text.bytes().map(|b| if b.is_ascii_uppercase() { 0xE140 + u16::from(b - b'A') } else { b.into() }).collect();
        let order = order(&codes, 0..codes.len(), codes.len(), paragraph, State::new(paragraph));
        order.map_or(text.into(), |order| order.shown.into_iter().map(|at| char::from(text.as_bytes()[at])).collect())
    }

    #[test]
    fn hebrew_goes_backward_and_other_text_and_numbers_stay_as_they_are() {
        for (text, in_english, in_hebrew) in [
            ("ab cd", "ab cd", "ab cd"),
            ("ab CD ef", "ab DC ef", "ef DC ab"),
            ("AB 12, CD", "DC ,12 BA", "DC ,12 BA"),
            ("AB cd EF", "BA cd FE", "FE cd BA"),
        ] {
            assert_eq!([shown(text, Direction::Right), shown(text, Direction::Left)], [in_english, in_hebrew], "{text}");
        }
    }

    #[test]
    fn a_line_goes_on_as_the_one_before_it_ended() {
        let codes = [0xE140, 0x20, 0x31, 0x20, 0x32, 0x20, 0xE141];
        let first = order(&codes, 0..4, 3, Direction::Right, State::new(Direction::Right)).unwrap();
        let second = order(&codes, 4..7, 7, Direction::Right, first.state).unwrap();
        assert_eq!(first.shown, [2, 1, 0]);
        // At the beginning of a paragraph the number would stay on the left.
        assert_eq!(second.shown, [6, 5, 4]);
        assert_eq!(order(&codes, 4..7, 7, Direction::Right, State::new(Direction::Right)).unwrap().shown, [4, 5, 6]);
    }
}
