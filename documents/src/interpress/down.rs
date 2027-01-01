//! Lines that run from the top down. Each of their characters is put in its
//! own place, in the middle of its line.
use super::super::accent;
use super::super::layout::{missing_ascent, Line, Placed, Role};
use super::super::text::{Style, Underline};
use super::super::vertical::is_form;
use super::super::xchar;
use super::press::Press;

/// How far down its cell a character stands, in tenths of a mica for each
/// point of its size.
const DOWN: i32 = 315;

impl Press {
    /// `top` is where the block begins, in points.
    pub(super) fn down(&mut self, line: &Line<'_>, top: i32) {
        let middle = line.rows.end - (line.height - line.height / 2) - 1;
        let (start, limit) = (self.micas(top) + line.paper.shift, self.micas(top) + line.paper.limit);
        let wide = |c: usize| line.paper.wide(&line.characters, c..c + 1);
        let mut tops = Vec::with_capacity(line.characters.len() + 1);
        let mut y = start + line.paper.begin;
        for (i, c) in line.characters.iter().enumerate() {
            tops.push(y);
            y = if matches!(c.role, Role::Tab { .. }) { start + c.paper } else { y + wide(i) };
        }
        tops.push(y);
        // Up to where colors lie under the text.
        let mut colored = start + line.paper.begin;
        let mut begin = 0;
        let mut looks = line.paper.looks.iter().peekable();
        let mut size = 0;
        for run in line.characters.chunk_by(alike) {
            for (at, c) in (begin..).zip(run) {
                while let Some(look) = looks.next_if(|look| look.before <= at) {
                    self.look((look.face, look.language), 0);
                    size = i32::from(look.face.size);
                }
                let is_tab = matches!(c.role, Role::Tab { .. });
                // A tab has one color with the character after it, if that is
                // of the first character set.
                let goes_on = is_tab && line.characters.get(at + 1).is_some_and(|next| next.style == c.style && next.code >> 8 == 0);
                if goes_on {
                    self.ink(c.style.ink);
                } else if self.has_colors() && c.style.highlight.is_some() && colored < tops[at + 1] {
                    self.highlight_down(c.style.ground, line.height, [colored, tops[at + 1]].map(|y| (self.micas(middle), y)));
                }
                if !goes_on {
                    colored = tops[at + 1];
                }
                if is_tab || c.role == Role::Dot {
                    continue;
                }
                let raised = if xchar::stands_over(c.code) && !accent::is_below(c.code) { lift(&line.characters[at..]) } else { 0 };
                let wide = c.glyph.map_or_else(|| 35 * (size / 2 + 2), |g| g.mica);
                let is_lost = c.glyph.is_none() && !is_form(c.code);
                let down = if is_lost { 35 * missing_ascent(size) } else { DOWN * size / 10 };
                self.place(self.micas(middle) + self.micas(c.raised) - wide / 2, tops[at] + down - raised);
                self.tint(c.style.ink);
                self.character(c.code);
                self.show();
            }
            let end = begin + run.len();
            self.beside(&run[0].style, self.micas(middle), [tops[begin], tops[end].min(limit)]);
            begin = end;
        }
    }

    /// Draws the lines of underlined and struck out text, at its right and
    /// through its middle.
    fn beside(&mut self, style: &Style, middle: i32, [from, to]: [i32; 2]) {
        let size = i32::from(style.face.size);
        let right = self.micas(size) * 3 / 5;
        let under: &[i32] = match style.underline {
            Underline::None => &[],
            Underline::Single => &[0],
            Underline::Double => &[0, 4],
        };
        for across in under.iter().map(|&more| right + more * size).chain(style.strikeout.then_some(0)) {
            self.line_between([from, to].map(|y| (middle + across, y)), 3 * size);
        }
    }
}

/// Whether two characters next to each other have one line beside them.
fn alike(a: &Placed<'_>, b: &Placed<'_>) -> bool {
    a.style == b.style && (!a.style.ruled() || a.code >> 8 == b.code >> 8 && !is_form(a.code))
}

/// How far an accent goes up for the letter it stands over, if that is a high one.
fn lift(characters: &[Placed<'_>]) -> i32 {
    let size = characters.first().map_or(0, |c| i32::from(c.style.face.size));
    let high = size / 4 * 40;
    match characters.iter().filter_map(|c| xchar::spelled(c.code).pop()).find(|&code| !xchar::stands_over(code)).map(u16::to_be_bytes) {
        Some([0, b't']) => high * 3 / 4,
        Some([0, b'A'..=b'Z' | b'b' | b'd' | b'f' | b'h' | b'k' | b'l' | 0xE2 | 0xE8 | 0xF2 | 0xF8]) => high,
        Some([0x23, 0x44 | 0x45]) => high,
        Some([0x27, 0x21..=0x4E | 0xA1..=0xA5 | 0x52 | 0x57 | 0x5B | 0x66 | 0x73 | 0x77 | 0x78 | 0x79 | 0x7C | 0x7E | 0xD2]) => high,
        _ => 0,
    }
}
