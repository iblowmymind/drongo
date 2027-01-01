//! What a page of a document says, to find, select and copy.
use super::accent::parts;
use super::arabic;
use super::equation::{older_glyph, Piece, Unit};
use super::layout::{shown, Layout, Marked, Placed, Role};
use super::place::{Block, Item, Placing};
use super::reading::{Line, MOST};
use super::shape::Point;
use super::stroke::Area;
use super::vertical::{self, Orientation};
use super::{unicode, Document, Held, Picture, Resources, Result};
use unicode_normalization::UnicodeNormalization;

/// The Unicode character of one that is no accent. One that Unicode has not
/// is a replacement character, so that a copy shows something is missing.
fn spelled(code: u16) -> char {
    match arabic::letter(shown(vertical::typed(code))) {
        0x213E | 0xEE2D => '-',
        code => unicode::character(code).unwrap_or(char::REPLACEMENT_CHARACTER),
    }
}

/// Which way characters that touch go on.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    Right,
    Left,
}

/// Characters that follow one another without a tab, as far as they are
/// inside `clip`. Where Arabic or Hebrew meets other text a line is divided.
fn part(characters: &[Placed<'_>], baseline: i32, clip: Area) -> Vec<Line> {
    let inside = |c: &&Placed<'_>| c.x < clip.x + clip.width && c.x + c.width > clip.x;
    let kept: Vec<_> = characters.iter().filter(|c| !matches!(c.role, Role::Dot | Role::Link)).filter(inside).collect();
    let is_text = |c: &&Placed<'_>| c.role != Role::Pad;
    let (Some(first), Some(last)) = (kept.iter().position(is_text), kept.iter().rposition(is_text)) else { return Vec::new() };
    let mut rest = &kept[first..=last];
    if rest.windows(2).all(|pair| pair[0].x <= pair[1].x) {
        return one_way(rest, Way::Right, baseline).into_iter().collect();
    }
    let mut lines = Vec::new();
    while !rest.is_empty() {
        let (mut way, mut len, mut last) = (None, 1, rest[0]);
        for c in &rest[1..] {
            if !arabic::is_sign(c.code) {
                let now = if (c.x + c.width - last.x).abs() <= 1 {
                    Way::Left
                } else if (last.x + last.width - c.x).abs() <= 1 {
                    Way::Right
                } else {
                    break;
                };
                if *way.get_or_insert(now) != now {
                    break;
                }
                last = c;
            }
            len += 1;
        }
        let (these, others) = rest.split_at(len);
        lines.extend(one_way(these, way.unwrap_or(Way::Right), baseline));
        rest = others;
    }
    lines
}

fn one_way(kept: &[&Placed<'_>], way: Way, baseline: i32) -> Option<Line> {
    let edges = |c: &Placed<'_>| match way {
        Way::Right => [c.x, c.x + c.width],
        Way::Left => [c.x + c.width, c.x],
    };
    let begin = edges(kept.first()?)[0];
    let (mut text, mut ends, mut accents) = (String::new(), Vec::new(), Vec::new());
    for c in kept {
        if let Some(accent) = unicode::accent(c.code) {
            accents.push(accent);
            continue;
        }
        let own: Vec<char> = match &c.mark {
            Marked::Under { accents, .. } => accents.iter().flat_map(|accent| parts(accent.code)).filter_map(unicode::accent).collect(),
            Marked::None | Marked::Over { .. } => Vec::new(),
        };
        for one in std::iter::once(spelled(c.code)).chain(accents.drain(..).rev()).chain(own.into_iter().rev()).nfc() {
            text.push(one);
            // A sign takes no room behind its letter.
            let end = if arabic::is_sign(c.code) { ends.last().copied().unwrap_or(0.0) } else { (edges(c)[1] - begin) as f32 };
            ends.push(end);
        }
    }
    let size = kept.iter().map(|c| c.style.face.size).max()?;
    (!text.is_empty()).then(|| Line { at: (begin as f32, baseline as f32), toward: (1.0, 0.0), size: size.into(), text, ends })
}

/// The lines of a block, in parts between its tabs.
fn block(layout: &Layout<'_>, block: &Block, clip: Area, lines: &mut Vec<Line>) -> Result<()> {
    for line in layout.shown(block)? {
        let height = line.characters.iter().map(|c| i32::from(c.style.face.size)).max().unwrap_or(0);
        if line.orientation == Orientation::Down {
            let middle = line.rows.end - line.height / 2;
            if (clip.x..clip.x + clip.width).contains(&middle) && line.rows.contains(&middle) {
                // To read it the page is turned to the left.
                let clip = Area { x: clip.y, y: clip.x, width: clip.height, height: clip.width };
                let parts = line.characters.split(|c| matches!(c.role, Role::Tab { .. })).flat_map(|c| part(c, middle - height / 2, clip));
                lines.extend(parts.map(|line| Line { at: (line.at.1, line.at.0), toward: (0.0, 1.0), ..line }));
            }
            continue;
        }
        // What shows less than its lower third is taken for hidden.
        let middle = line.baseline - height / 3;
        if (clip.y..clip.y + clip.height).contains(&middle) && line.rows.contains(&middle) {
            lines.extend(line.characters.split(|c| matches!(c.role, Role::Tab { .. })).flat_map(|c| part(c, line.baseline, clip)));
        }
    }
    Ok(())
}

/// Letters of an equation that follow one another on one line.
#[derive(Default)]
struct Run {
    line: Option<Line>,
}

impl Run {
    /// Adds a letter, and gives the line before it if it begins another.
    fn letter(&mut self, code: u16, size: u8, at: Point, width: i32) -> Option<Line> {
        /// What is nearer to the end of the line than this goes on with it.
        const NEAR: f32 = 3.0;
        let (x, y) = (at.x as f32, at.y as f32);
        let goes_on = |line: &Line| line.at.1 == y && line.size == f32::from(size) && line.ends.last().is_some_and(|end| (line.at.0 + end - x).abs() < NEAR);
        let done = self.line.take_if(|line| !goes_on(line));
        let line = self.line.get_or_insert_with(|| Line { at: (x, y), toward: (1.0, 0.0), size: size.into(), text: String::new(), ends: Vec::new() });
        line.text.push(spelled(code));
        line.ends.push(x + width as f32 - line.at.0);
        done
    }
}

impl Document {
    /// The text of page `n`, from 0, where `draw` shows it: block by block,
    /// each block from its top down.
    pub fn text(&self, n: usize, resources: &Resources) -> Result<Vec<Line>> {
        let size = self.page_size(n)?;
        let layout = Layout::new(&self.text, resources, self.pages[n].number.to_string(), self.sizes);
        let mut lines = Vec::new();
        for (item, clip) in Placing::page(&self.zone, &layout, self.page(n)?, size)? {
            match item {
                Item::Text(text) => block(&layout, &text, clip, &mut lines)?,
                Item::Illustration { area, drawn } => {
                    // Only drawing it tells where its texts are.
                    let mut picture = Picture::new(size);
                    picture.cut(clip);
                    self.illustrations.draw(&mut picture, &resources.points, area, drawn, &mut |picture, held| {
                        let Held::Text { node, x, y, .. } = held else { return };
                        // As in `draw`, what is not there is left out.
                        if let Ok(Some((text, clip))) = self.held_text(&layout, node, (x, y), picture.shown()) {
                            let _ = block(&layout, &text, clip, &mut lines);
                        }
                    });
                }
                Item::Equation(number, corner) => {
                    let mut run = Run::default();
                    for piece in self.equations.pieces(number, corner, Unit::Pixels, &resources.fonts) {
                        match piece {
                            Piece::Text(node, at) => {
                                // As in `draw`, what is not there is left out.
                                let Ok(text) = self.equation_text(&layout, node, at) else { continue };
                                block(&layout, &text, clip, &mut lines)?;
                            }
                            Piece::Letter { face, code, at, .. } => {
                                let width = older_glyph(&resources.fonts, face, code).map_or(0, |glyph| glyph.width);
                                lines.extend(run.letter(code, face.size, at, width));
                            }
                            Piece::Symbol(..) | Piece::Over(_) | Piece::Empty(_) | Piece::Slash { .. } | Piece::Bar(_) => {}
                        }
                    }
                    lines.extend(run.line.take());
                }
                Item::Begins | Item::Ends | Item::Caption(_) | Item::White(_) | Item::Strips(..) | Item::Background { .. } | Item::Border(_) | Item::Rule(_) | Item::Ground(..) | Item::Corner(..) | Item::Image(_) | Item::Inserted { .. } | Item::Grid(..) | Item::OutOfUse(_) | Item::Shape { .. } => {}
            }
        }
        let mut most = MOST;
        lines.retain(|line| {
            most = most.saturating_sub(line.ends.len());
            most > 0
        });
        Ok(lines)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::made;
    use super::*;

    fn said(document: &[u8]) -> Vec<(f32, f32, String)> {
        let lines = Document::open(document).unwrap().text(0, &Resources::default()).unwrap();
        lines.into_iter().map(|line| (line.at.0, line.at.1, line.text)).collect()
    }

    fn texts(document: &[u8]) -> Vec<String> {
        said(document).into_iter().map(|line| line.2).collect()
    }

    #[test]
    fn hebrew_and_arabic_are_told_in_the_order_they_are_read() {
        let lines = |text, look| Document::open(&made::document(text, look, 1)).unwrap().text(0, &Resources::default()).unwrap();
        let [before, hebrew, after] = &lines("|a \u{5D0}\u{5D1} b", made::LEFT)[..] else { panic!() };
        assert_eq!([&before.text, &hebrew.text, &after.text], ["a ", "\u{5D0}\u{5D1}", " b"]);
        // It begins where it ends, and goes back to where the text before it ends.
        assert_eq!(hebrew.at.0 + hebrew.ends[1], before.at.0 + before.ends[1]);
        assert_eq!(hebrew.at.0, after.at.0);
        // Joined letters are told as the letters, signs with them.
        let arabic = "\u{643}\u{64E}\u{62A}\u{628}";
        assert_eq!(texts(&made::document(&format!("|{arabic}"), made::FROM_THE_RIGHT, 1)), [arabic]);
    }

    #[test]
    fn a_full_line_of_japanese_is_spread_between_its_characters() {
        let text = format!("|{}", "\u{3042}".repeat(20));
        let ends = |look| Document::open(&made::document(&text, look, 1)).unwrap().text(0, &Resources::default()).unwrap()[0].ends.clone();
        let (left, justified) = (ends(made::LEFT), ends(made::JUSTIFIED));
        assert_eq!((left.len(), left.last(), justified.len(), justified.last()), (14, Some(&98.0), 14, Some(&100.0)));
    }

    #[test]
    fn a_line_is_told_with_its_spaces_and_is_divided_at_a_tab() {
        assert_eq!(said(&made::document("|ab c;/d", made::LEFT, 1)), [(10.0, 19.0, "ab c".into()), (52.0, 31.0, "d".into())]);
    }

    #[test]
    fn an_accent_is_joined_to_its_letter() {
        assert_eq!(texts(&made::document("|a^nb", made::LEFT, 1)), ["a\u{f1}b"]);
    }

    #[test]
    fn text_below_the_end_of_its_block_is_not_told() {
        assert_eq!(texts(&made::high(10, "|ab;cd", made::LEFT, 1)), ["ab"]);
    }

    #[test]
    fn the_text_of_a_table_is_told_where_its_cell_is() {
        assert_eq!(said(&made::table("|ab", false, made::NONE)), [(15.0, 49.0, "ab".into())]);
    }

    #[test]
    fn text_that_runs_down_is_told_from_the_top_in_lines_from_the_right() {
        let lines = Document::open(&made::down("|a\u{3041}b/c|d", made::LEFT)).unwrap().text(0, &Resources::default()).unwrap();
        let told: Vec<_> = lines.iter().map(|line| (line.at, line.toward, line.text.as_str(), line.ends.clone())).collect();
        let down = (0.0, 1.0);
        assert_eq!(told, [((99.0, 10.0), down, "a\u{3041}b", vec![10.0, 20.0, 30.0]), ((99.0, 49.0), down, "c", vec![10.0]), ((87.0, 10.0), down, "d", vec![10.0])]);
    }
}
