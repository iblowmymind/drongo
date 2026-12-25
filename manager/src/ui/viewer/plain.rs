//! A plain text on a sheet, to find, select and copy in as in the pages of
//! a document.

use super::text::{Text, Words};
use crate::model::Line;
use crate::ui::{paint, style, theme};
use eframe::egui::{self, epaint::text::TextFormat, pos2, text::LayoutJob, vec2, Color32, Galley, Rect};
use std::sync::Arc;

/// About how many lines are laid out and drawn together.
const BLOCK: usize = 60;
/// Above and below the sheet.
const EDGE: f32 = 20.;
const SIZE: f32 = 15.;

pub struct Plain {
    source: String,
    text: Text,
    laid: Laid,
    /// The part of it all that is in view.
    view: Rect,
}

/// The text as it is broken into lines for a width.
#[derive(Default)]
struct Laid {
    /// The width, and the pixels of a point.
    at: (f32, f32),
    /// Where each block is on the sheet's inside, and its lines.
    blocks: Vec<(Rect, Arc<Galley>)>,
}

/// The parts of a text that are laid out together, without the line end
/// after each: they end at an empty line if there is one, since nothing is
/// found over the end of a block.
fn blocks(text: &str) -> Vec<&str> {
    let (mut blocks, mut begin, mut end, mut lines) = (Vec::new(), 0, 0, 0);
    for line in text.split('\n') {
        end += line.len();
        lines += 1;
        if lines >= 4 * BLOCK || lines >= BLOCK && line.trim().is_empty() {
            blocks.push(&text[begin..end]);
            (begin, lines) = (end + 1, 0);
        }
        end += 1;
    }
    if lines > 0 {
        blocks.push(&text[begin..]);
    }
    blocks
}

/// The lines of a block of `source` that begins at byte `begin`, with the
/// byte each begins at.
fn lines(galley: &Galley, mut begin: usize) -> Vec<(usize, Line)> {
    let line = |row: &egui::epaint::text::PlacedRow| {
        let glyphs = &row.row.glyphs;
        let first = glyphs.first().map_or(0., |g| g.pos.x);
        let base = glyphs.first().map_or(row.row.size.y, |g| g.pos.y);
        let line = Line {
            at: [row.pos.x + first, row.pos.y + base],
            toward: [1., 0.],
            size: SIZE,
            text: glyphs.iter().map(|g| g.chr).collect(),
            ends: glyphs.iter().map(|g| g.pos.x + g.advance_width - first).collect(),
        };
        let at = begin;
        begin += line.text.len() + usize::from(row.ends_with_newline);
        (at, line)
    };
    galley.rows.iter().map(line).collect()
}

impl Plain {
    pub fn new(source: String) -> Plain {
        Plain { source, text: Text::default(), laid: Laid::default(), view: Rect::NOTHING }
    }

    /// The button that opens the find field, for a bar; right to left.
    pub fn finds(&mut self, ui: &mut egui::Ui) {
        self.text.button(ui);
    }

    /// Whether the find field is open, which Escape closes first.
    pub fn is_finding(&self) -> bool {
        self.text.is_finding()
    }

    fn lay(&mut self, ui: &egui::Ui, wide: f32) {
        let at = (wide, ui.ctx().pixels_per_point());
        if self.laid.at == at {
            return;
        }
        let format = TextFormat { line_height: Some(23.), ..TextFormat::simple(style::text_font(SIZE, false), Color32::PLACEHOLDER) };
        let (mut top, mut begin) = (0., 0);
        let (mut placed, mut pages) = (Vec::new(), Vec::new());
        for block in blocks(&self.source) {
            let mut job = LayoutJob::single_section(block.to_string(), format.clone());
            job.wrap.max_width = wide;
            let galley = ui.painter().layout_job(job);
            pages.push(lines(&galley, begin));
            begin += block.len() + 1;
            let high = galley.size().y;
            placed.push((Rect::from_min_size(pos2(0., top), vec2(wide, high)), galley));
            top += high;
        }
        self.laid = Laid { at, blocks: placed };
        self.text.lay(Words::plain(self.source.clone(), pages));
    }

    /// The text, in all the room there is, and the keys for it.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let reading = self.laid.blocks.iter().position(|b| b.0.bottom() > self.view.top()).unwrap_or(0);
        self.text.bar(ui, reading, self.laid.blocks.len());
        let room = ui.available_rect_before_wrap();
        ui.painter().rect_filled(room, 0., theme::desk(ui.visuals()));
        let wide = 680_f32.min(room.width() - 16.);
        let pad = if room.width() < 700. { 18. } else { 48. };
        self.lay(ui, wide - 2. * pad);
        let high = self.laid.blocks.last().map_or(0., |b| b.0.bottom()) + 2. * pad;
        let sheet = vec2(wide, high.max(room.height() - 2. * EDGE));
        // Where the text begins, from the top left of everything.
        let inside = vec2((room.width() - wide) / 2. + pad, EDGE + pad);
        let mut area = egui::ScrollArea::vertical().id_salt("plain").auto_shrink(false);
        if let Some((block, at)) = self.text.go().and_then(|(n, at)| Some((self.laid.blocks.get(n)?.0, at))) {
            let y = inside.y + block.top() + at.y;
            // In the upper half, unless it is in view already.
            if !(self.view.top() + 40. ..self.view.bottom() - 40.).contains(&y) {
                area = area.vertical_scroll_offset((y - 0.4 * room.height()).max(0.));
            }
        }
        area.show_viewport(ui, |ui, view| {
            self.view = view;
            let (field, over) = ui.allocate_exact_size(vec2(room.width(), sheet.y + 2. * EDGE), self.text.sense(ui));
            let page = Rect::from_min_size(field.min + inside - vec2(pad, pad), sheet);
            paint::shadow(ui, page, 0, 2, 10, 76);
            ui.painter().rect_filled(page, 0., style::page_fill(ui.visuals()));
            let mut drawn = Vec::new();
            for (n, (block, galley)) in self.laid.blocks.iter().enumerate() {
                let block = block.translate(field.min.to_vec2() + inside);
                if ui.is_rect_visible(block) {
                    self.text.paint(ui, n, block, 1.);
                    ui.painter().galley(block.min, galley.clone(), ui.visuals().text_color());
                    drawn.push((n, block));
                }
            }
            self.text.point(ui, &over, &drawn, 1.);
        });
        self.text.keys(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Key, Modifiers};

    struct Screen {
        ctx: egui::Context,
        plain: Plain,
        copied: Vec<String>,
    }

    impl Screen {
        fn new(text: &str) -> Screen {
            let ctx = egui::Context::default();
            style::install(&ctx);
            let mut s = Screen { ctx, plain: Plain::new(text.into()), copied: Vec::new() };
            (0..3).for_each(|_| s.frame(800., Vec::new()));
            s
        }

        fn frame(&mut self, wide: f32, events: Vec<Event>) {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(wide, 600.))), events, ..Default::default() };
            let plain = &mut self.plain;
            let mut out = self.ctx.run_ui(input, |ui| plain.show(ui));
            out.textures_delta.clear();
            self.copied.extend(out.platform_output.commands.into_iter().filter_map(|c| if let egui::OutputCommand::CopyText(t) = c { Some(t) } else { None }));
        }

        fn key(&mut self, key: Key) {
            self.frame(800., vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND }]);
            self.frame(800., Vec::new());
        }
    }

    #[test]
    fn all_of_a_text_is_copied_as_it_is_in_the_file_however_it_is_broken_into_lines() {
        let text = format!("Dear Becky,\n\n\tone\ttwo  \n{}\n\n{}\nçay\n", "a long line of words ".repeat(40), "line\n\n".repeat(200));
        let mut s = Screen::new(&text);
        s.key(Key::A);
        s.frame(800., vec![Event::Copy]);
        // What is selected stays so at another width.
        s.frame(420., Vec::new());
        s.frame(420., vec![Event::Copy]);
        assert_eq!(s.copied, [text.clone(), text]);
    }

    #[test]
    fn a_word_far_down_is_found_and_comes_in_view() {
        let mut s = Screen::new(&format!("{}the Whitewashed\nfence\n{}", "plank\n".repeat(700), "plank\n".repeat(700)));
        s.key(Key::F);
        s.frame(800., vec![Event::Text("whitewashed fence".into())]);
        (0..3).for_each(|_| s.frame(800., Vec::new()));
        assert!(s.plain.view.top() > 700. * 20., "{:?}", s.plain.view);
        assert!(s.plain.is_finding());
    }

    #[test]
    fn a_text_is_laid_out_in_blocks_that_together_are_all_of_it() {
        for text in ["", "one", "one\n", "\n\n", &"a\n".repeat(1000), &"a\n\n".repeat(100)] {
            assert_eq!(blocks(text).join("\n"), *text);
        }
        assert_eq!(blocks(&"a\n\n".repeat(100)).iter().map(|b| b.split('\n').count()).max(), Some(BLOCK));
    }
}
