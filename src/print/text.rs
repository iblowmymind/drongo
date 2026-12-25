//! What a printed page says: its characters where they are, put together
//! into lines, so that text can be found, selected and copied.  A master
//! leaves no spaces between words, or shows every word on its own; a line
//! here has them.

use crate::xns::unicode;
use unicode_normalization::UnicodeNormalization;

/// The most characters of a page that are kept.
pub const MOST: usize = 100_000;

/// A character as a printer shows it, in dots from the top left corner of
/// the sheet.
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    /// Its code in the Xerox standard, 0 for one that has none.
    pub code: u16,
    /// Its place on the baseline, and the next character's.
    pub from: (f64, f64),
    pub to: (f64, f64),
    /// From the baseline to one em above it.
    pub up: (f64, f64),
}

/// Characters that follow one another on a baseline, in points from the top
/// left corner of the sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// Where the baseline begins.
    pub at: (f32, f32),
    /// Which way it goes, one point long.
    pub toward: (f32, f32),
    /// The height of an em.
    pub size: f32,
    pub text: String,
    /// How far along the baseline each character ends; the next one begins
    /// there.
    pub ends: Vec<f32>,
}

impl Line {
    pub fn json(&self) -> serde_json::Value {
        // A tenth of a point is less than a dot of a screen.
        let tenth = |v: f32| (f64::from(v) * 10.0).round() / 10.0;
        let ends: Vec<f64> = self.ends.iter().map(|e| tenth(*e)).collect();
        serde_json::json!({"at": [tenth(self.at.0), tenth(self.at.1)], "toward": [self.toward.0, self.toward.1], "size": tenth(self.size), "text": self.text, "ends": ends})
    }
}

/// Parts of the size: how far a character may stand from where the one
/// before it ends and still go on with its line, the least that is a space
/// between words, how far off the baseline it may be, and how near the same
/// character is the same one printed again.
const AHEAD: f64 = 1.2;
const BACK: f64 = 0.4;
const SPACE: f64 = 0.17;
const OFF: f64 = 0.15;
const AGAIN: f64 = 0.1;

/// How many of the last lines a character may go on with.
const OPEN: usize = 8;

/// A line being put together, in dots.
struct Run {
    at: (f64, f64),
    toward: (f64, f64),
    size: f64,
    text: Vec<(char, f64)>,
}

impl Run {
    fn end(&self) -> f64 {
        self.text.last().map_or(0.0, |c| c.1)
    }

    /// A place on the sheet: how far along the line, and off it.
    fn place(&self, (x, y): (f64, f64)) -> (f64, f64) {
        let (dx, dy) = (x - self.at.0, y - self.at.1);
        (dx * self.toward.0 + dy * self.toward.1, dy * self.toward.0 - dx * self.toward.1)
    }

    /// Whether a character of this direction and size at `from` goes on
    /// with the line.
    fn takes(&self, from: (f64, f64), toward: (f64, f64), size: f64) -> bool {
        let (along, off) = self.place(from);
        let gap = along - self.end();
        let same_way = toward.0 * self.toward.0 + toward.1 * self.toward.1 > 0.999;
        let alike = (0.5..=2.0).contains(&(size / self.size));
        same_way && alike && off.abs() <= OFF * self.size && gap >= -BACK * self.size && gap <= AHEAD * self.size
    }

    /// Whether the line already has this character here.
    fn has(&self, c: char, from: (f64, f64)) -> bool {
        let (along, off) = self.place(from);
        let near = AGAIN * self.size;
        let after = self.text.partition_point(|t| t.1 <= along - near);
        let mut begins = after.checked_sub(1).map_or(0.0, |i| self.text[i].1);
        off.abs() <= near
            && self.text[after..].iter().take_while(|t| t.1 - near <= along + self.size).any(|(k, end)| {
                let here = *k == c && (begins - along).abs() <= near;
                begins = *end;
                here
            })
    }

    fn push(&mut self, chars: impl IntoIterator<Item = char>, from: (f64, f64), to: (f64, f64)) {
        let (begin, end) = (self.place(from).0, self.place(to).0);
        let before = self.end();
        let floor = self.text.len().checked_sub(2).map_or(0.0, |i| self.text[i].1);
        if begin - before > SPACE * self.size && self.text.last().is_some_and(|c| c.0 != ' ') {
            self.text.push((' ', begin));
        } else if let Some(last) = self.text.last_mut() {
            last.1 = begin.max(floor);
        }
        self.text.extend(chars.into_iter().map(|c| (c, end.max(begin).max(floor))));
    }

    fn line(self, points: f64) -> Option<Line> {
        let kept = self.text.iter().rposition(|c| c.0 != ' ')? + 1;
        let p = |v: f64| (v * points) as f32;
        let (chars, ends): (String, Vec<f32>) = self.text[..kept].iter().map(|(c, end)| (*c, p(*end))).unzip();
        let whole = |v: f32| v.is_finite();
        let line = Line { at: (p(self.at.0), p(self.at.1)), toward: (self.toward.0 as f32, self.toward.1 as f32), size: p(self.size), text: chars, ends };
        ([line.at.0, line.at.1, line.size].into_iter().all(whole) && line.ends.iter().all(|e| whole(*e))).then_some(line)
    }
}

/// Whether a character is a piece of a ruling, a pattern or a symbol, which
/// a text is better without unless Unicode has it.
fn is_drawing(code: u16) -> bool {
    matches!(code >> 8, 0x28..=0x2F | 0xEF)
}

/// The characters of a mark, `accents` over it.  One that Unicode has not
/// is a replacement character, so that a copy shows something is missing.
fn spelled(code: u16, accents: &mut Vec<char>) -> Vec<char> {
    let c = match code {
        // The hyphen of XC1-3-3.
        0xEE2D => '-',
        code => unicode::character(code).unwrap_or(char::REPLACEMENT_CHARACTER),
    };
    std::iter::once(c).chain(accents.drain(..).rev()).nfc().collect()
}

/// The lines of a page of `sheet` dots, in the order they were printed.
pub fn lines(marks: &[Mark], sheet: (f64, f64), dpi: f64) -> Vec<Line> {
    let mut runs: Vec<Run> = Vec::new();
    let mut accents = Vec::new();
    for m in marks.iter().take(MOST) {
        if let Some(a) = unicode::accent(m.code) {
            accents.push(a);
            continue;
        }
        let size = m.up.0.hypot(m.up.1);
        let on_sheet = (0.0..=sheet.0).contains(&m.from.0) && (0.0..=sheet.1).contains(&m.from.1);
        if !on_sheet || !size.is_finite() || size < 1.0 || ![m.to.0, m.to.1].iter().all(|v| v.is_finite()) {
            accents.clear();
            continue;
        }
        if is_drawing(m.code) && unicode::character(m.code).is_none() {
            continue;
        }
        let chars = spelled(m.code, &mut accents);
        let Some(&first) = chars.first() else { continue };
        // Its escapement says which way it goes; its em, if it has none.
        let (dx, dy) = (m.to.0 - m.from.0, m.to.1 - m.from.1);
        let wide = dx.hypot(dy);
        let toward = if wide > 0.02 * size { (dx / wide, dy / wide) } else { (-m.up.1 / size, m.up.0 / size) };
        let from = runs.len().saturating_sub(OPEN);
        let open = &mut runs[from..];
        if first != ' ' && open.iter().any(|r| r.has(first, m.from)) {
            continue;
        }
        match open.iter_mut().rev().find(|r| r.takes(m.from, toward, size)) {
            Some(r) => {
                r.push(chars, m.from, m.to);
                r.size = r.size.max(size);
            }
            None if first == ' ' => {}
            None => {
                let mut r = Run { at: m.from, toward, size, text: Vec::new() };
                r.push(chars, m.from, m.to);
                runs.push(r);
            }
        }
    }
    runs.into_iter().filter_map(|r| r.line(72.0 / dpi)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const EM: f64 = 50.0;

    /// Characters half an em wide from (x, y) on, to the right.
    fn shown(s: &str, x: f64, y: f64) -> Vec<Mark> {
        let place = |i: usize| (x + i as f64 * EM / 2.0, y);
        s.chars().enumerate().map(|(i, c)| Mark { code: c as u16, from: place(i), to: place(i + 1), up: (0.0, -EM) }).collect()
    }

    fn said(marks: &[Mark]) -> Vec<String> {
        lines(marks, (2550.0, 3300.0), 300.0).into_iter().map(|l| l.text).collect()
    }

    #[test]
    fn words_apart_have_a_space_between_them_and_columns_are_lines_of_their_own() {
        let page = [shown("Sales", 100.0, 200.0), shown("by", 240.0, 200.0), shown("May", 800.0, 200.0), shown("next", 100.0, 260.0)].concat();
        assert_eq!(said(&page), ["Sales by", "May", "next"]);
        let l = &lines(&page, (2550.0, 3300.0), 300.0)[0];
        // The space takes the room between the words.
        assert_eq!((l.at, l.ends[4], l.ends[5], l.text.chars().count()), ((24.0, 48.0), 30.0, 33.6, l.ends.len()));
    }

    #[test]
    fn a_line_printed_word_by_word_out_of_order_and_one_printed_twice_is_read_once() {
        let twice = [shown("bold", 100.0, 200.0), shown("bold", 101.0, 200.0), shown("all", 400.0, 200.0)].concat();
        assert_eq!(said(&twice), ["bold", "all"]);
        // Fonts take turns: two lines are being printed at once.
        let turns = [shown("one", 100.0, 200.0), shown("two", 100.0, 300.0), shown("1", 190.0, 200.0), shown("2", 190.0, 300.0)].concat();
        assert_eq!(said(&turns), ["one 1", "two 2"]);
    }

    #[test]
    fn a_character_goes_on_in_its_own_direction_and_off_the_sheet_there_is_none() {
        // Turned a quarter to the left, upwards on the sheet.
        let up = |c: char, i: f64| Mark { code: c as u16, from: (500.0, 900.0 - i * 25.0), to: (500.0, 875.0 - i * 25.0), up: (-EM, 0.0) };
        let page = [vec![up('u', 0.0), up('p', 1.0)], shown("out", 2600.0, 200.0), shown("low", 100.0, 3400.0)].concat();
        let l = lines(&page, (2550.0, 3300.0), 300.0);
        assert_eq!((l.len(), l[0].text.as_str(), l[0].toward), (1, "up", (0.0, -1.0)));
    }

    #[test]
    fn accents_hyphens_and_kanji_are_unicodes_and_rulings_are_left_out() {
        let mark = |code: u16, i: usize| Mark { code, from: (100.0 + i as f64 * 25.0, 200.0), to: (125.0 + i as f64 * 25.0, 200.0), up: (0.0, -EM) };
        let accent = Mark { to: (100.0, 200.0), ..mark(0xC2, 0) };
        assert_eq!(said(&[accent, mark(0x65, 0), mark(0xF1A8, 1), mark(0xEE2D, 2), mark(0x306C, 3), mark(0xEFE2, 4), mark(0xE345, 4)]), ["\u{e9}\u{e5}-一\u{fffd}"]);
    }
}
