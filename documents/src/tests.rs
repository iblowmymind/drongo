use super::beside::Edition;
use super::gvx_screen::GvxScreen;
use super::icon::Dot;
use super::imager::{Imager, Window};
use super::store::{Added, Content, FontStyle, Fonts, Pictures, Script, Store, StoreError};
use super::stroke::{Pattern, Stroke};
use super::*;

/// Files made for these tests; none of it comes from Xerox's software.
pub(crate) mod made {
    use super::super::interpress::{master::{Master, NEWEST}, op};
    /// The characters of a test, with `|` for a new paragraph, `/` for a
    /// tab, `#` for the page number, `^` for a tilde accent, `>` for a
    /// paragraph tab and `;` for a new line.
    fn text(s: &str) -> Vec<u8> {
        s.chars().flat_map(|c| match c {
            '|' => vec![0x1D],
            '/' => vec![0x09],
            '#' => vec![0x87],
            '^' => vec![0xC4],
            '>' => vec![0x89],
            ';' => vec![0x0D],
            // One letter of another set.
            '\u{5D0}'..='\u{5EA}' => other_set(0xE1, 0x40, c, '\u{5D0}'),
            '\u{621}'..='\u{652}' => other_set(0xE0, 0x41, c, '\u{621}'),
            '\u{3041}'..='\u{3093}' => other_set(0x24, 0x21, c, '\u{3041}'),
            other => vec![other as u8],
        }).collect()
    }

    fn other_set(set: u8, first: u8, c: char, like: char) -> Vec<u8> {
        vec![0xFF, set, first + (c as u32 - like as u32) as u8, 0xFF, 0]
    }

    fn long(at: usize) -> [u16; 2] {
        [at as u16, (at >> 16) as u16]
    }

    /// Paragraphs of the look given by their byte 13, with a right tab at
    /// 50 points.
    pub const LEFT: u8 = 0;
    pub const HYPHENATED: u8 = 2;
    pub const JUSTIFIED: u8 = 4;
    pub const CENTERED: u8 = 8;
    pub const AT_THE_RIGHT: u8 = 16;
    pub const FROM_THE_RIGHT: u8 = 32;

    /// A description of a 10 point face of a family with serifs.
    pub const fn face(family: u16) -> [u16; 4] {
        [0x0A40, 0x6000 | family << 1, 0x4000, 0]
    }

    /// A canvas with 300 dots to the inch down and 72 across.
    pub fn canvas(width: u16, height: u16, black: impl Fn(u16, u16) -> bool) -> Vec<u8> {
        let number = |n: u16| (n + 4000).to_be_bytes().to_vec();
        let ratio = |below: u32| [&[0xC4, 8, 0, 0, 0, 254][..], &below.to_be_bytes()].concat();
        let rows = (0..height).flat_map(|y| (0..width.next_multiple_of(32)).step_by(8).map(move |x| (x, y)));
        let dots: Vec<u8> = rows.map(|(x, y)| (0..8).fold(0, |bits, bit| bits << 1 | u8::from(x + bit < width && black(x + bit, y)))).collect();
        let pixels = [&(0xE900_0000 | (dots.len() as u32 + 4)).to_be_bytes()[..], &[0, 1], &width.to_be_bytes(), &dots].concat();
        let parts = [b"Interpress/Xerox/2.1/RasterEncoding/1.0 \xA0\x66".to_vec(), ratio(3_000_000), ratio(720_000), number(2), vec![0xA1, 0x1B], number(width), number(height), pixels, vec![0xA1, 0xC2, 0xA0, 0x67]];
        parts.concat()
    }

    /// How a canvas in color holds its dots.
    #[derive(Clone, Copy)]
    pub enum Dots {
        Bytes,
        /// In rows, with so many bits each.
        Bits(u16),
    }

    /// A canvas in color, whose dots have the numbers of these colors.
    pub fn color_canvas(width: u16, height: u16, colors: &[[i16; 3]], dots: Dots, number: impl Fn(u16, u16) -> u8) -> Vec<u8> {
        let mut out = Master::new(NEWEST);
        out.op(op::BEGIN);
        out.op(op::LBRACE);
        out.put(&[0, 0], op::FSET);
        out.op(op::RBRACE);
        out.op(op::LBRACE);
        out.ratio(254, 720_000);
        out.ratio(254, 720_000);
        out.op(op::SCALE2);
        out.op(op::CONCATT);
        for color in colors {
            out.put(&[color[0].into(), color[1].into(), color[2].into(), 3], op::MAKEVEC);
            out.put(&[0], op::FGET);
            out.op(op::DO);
        }
        out.put(&[colors.len() as i32], op::MAKEVEC);
        out.put(&[1], op::FSET);
        for n in [height, width] {
            out.number(n.into());
        }
        match dots {
            Dots::Bytes => out.sequence(8, &std::iter::once(1).chain((0..height).flat_map(|y| (0..width).map(move |x| (x, y))).map(|(x, y)| number(x, y))).collect::<Vec<_>>()),
            Dots::Bits(bits) => {
                let in_byte = 8 / bits;
                let rows = (0..height).flat_map(|y| (0..width.next_multiple_of(32 / bits)).step_by(in_byte.into()).map(move |x| (x, y)));
                out.pixels(bits, width, rows.map(|(x, y)| (x..x + in_byte).fold(0, |byte, x| byte | if x < width { number(x, y) << (8 - bits * (x % in_byte + 1)) } else { 0 })));
            }
        }
        out.op(op::MAKEPIXELARRAY);
        out.op(op::RBRACE);
        out.op(op::END);
        out.finish()
    }

    /// The page tree as it is stored, node by node.
    struct Tree(Vec<u16>);

    impl Tree {
        fn new() -> Tree {
            Tree(vec![0xA72E, 0, 0, 0, 0, 0, 0, 1, 0, 0])
        }

        fn node(&mut self, class: u16, data: &[u16]) -> u16 {
            let at = self.0.len() as u16;
            self.0.push(data.len() as u16 + 2);
            self.0.push(class << 1);
            self.0.extend(data);
            at << 3
        }

        /// Puts what a column holds on a page of 120 by 80 numbered 7, 10
        /// points from its top and left.
        fn page(mut self, held: u16) -> Vec<u16> {
            let column = self.node(2, &[0, 0, 0, 0, 100, 60, held]);
            let side = self.node(3, &[0, column, 0, 0, 10, 60, 0]);
            let body = self.node(4, &[0, 0, 0, 0, 60, 120, side]);
            let top = self.node(3, &[0, body, 0, 0, 120, 10, 0]);
            let page = self.node(6, &[0, 0, 0, 0, 120, 80, top]);
            self.0[5] = self.node(0, &[0, 0, 0, 0, 0, 0, 1, 0, page, 7]);
            self.0
        }
    }

    /// A document with one block of 100 points by 60.
    pub fn document(content: &str, look: u8, family: u16) -> Vec<u8> {
        high(60, content, look, family)
    }

    /// A page with nothing but this heading.
    pub fn heading(content: &str) -> Vec<u8> {
        let mut tree = Tree::new();
        // The page comes behind its heading, which names it.
        let page = (tree.0.len() as u16 + 17) << 3;
        let block = tree.node(53, &[page, 0, 0, 0, 5, 0, 0, 0, 0, 100, 60, 0, 0, 0, 0]);
        let page = tree.node(6, &[0, 0, 0, 0, 120, 80, block]);
        tree.0[5] = tree.node(0, &[0, 0, 0, 0, 0, 0, 1, 0, page, 7]);
        with_text(tree.0, block, content, LEFT, 1)
    }

    /// The same with a block of this height.
    pub fn high(height: u16, content: &str, look: u8, family: u16) -> Vec<u8> {
        let mut tree = Tree::new();
        let block = tree.node(53, &[0, 0, 0, 0, 5, 0, 0, 0, 0, 100, height, 0, 0, 0, 0]);
        with_text(tree.page(block), block, content, look, family)
    }

    /// The same with text that runs from the top down.
    pub fn down(content: &str, look: u8) -> Vec<u8> {
        let mut tree = Tree::new();
        let block = tree.node(53, &[0, 0, 0, 0, 5, 0, 0, 0, 0, 100, 60, 0, 0, 1, 0]);
        with_text(tree.page(block), block, content, look, 1)
    }

    /// The same with a block 14 points wide.
    pub fn narrow(content: &str) -> Vec<u8> {
        let mut tree = Tree::new();
        let block = tree.node(53, &[0, 0, 0, 0, 5, 0, 0, 0, 0, 14, 60, 0, 0, 0, 0]);
        with_text(tree.page(block), block, content, LEFT, 1)
    }

    /// The same with a right margin wider than the block.
    pub fn no_room(content: &str) -> Vec<u8> {
        let mut tree = Tree::new();
        let block = tree.node(53, &[0, 0, 0, 0, 5, 0, 0, 0, 0, 100, 60, 101, 0, 0, 0]);
        with_text(tree.page(block), block, content, LEFT, 1)
    }

    /// The same with the page's columns in a list below a frame 20 points
    /// high that stands across all of them.
    pub fn below_a_frame(content: &str) -> Vec<u8> {
        let mut tree = Tree::new();
        let block = tree.node(53, &[0, 0, 0, 0, 5, 0, 0, 0, 0, 100, 40, 0, 0, 0, 0]);
        let column = tree.node(2, &[0, 0, 0, 0, 100, 40, block]);
        let side = tree.node(3, &[0, column, 0, 0, 10, 40, 0]);
        let columns = tree.node(4, &[0, 0, 0, 0, 40, 120, side]);
        let anchor = tree.node(54, &[0, columns, 0, 0, 0, 0, 0, 120, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        let body = tree.node(4, &[0, 0, 0, 0, 120, 60, anchor]);
        let top = tree.node(3, &[0, body, 0, 0, 120, 10, 0]);
        let page = tree.node(6, &[0, 0, 0, 0, 120, 80, top]);
        tree.0[5] = tree.node(0, &[0, 0, 0, 0, 0, 0, 1, 0, page, 7]);
        with_text(tree.0, block, content, LEFT, 1)
    }

    /// A document with a frame of 20 points by 12 that shows a picture of 4
    /// dots by 2, one to the point: black at its corners above, between
    /// them below. `looks` says how large and where.
    pub fn picture(looks: u16) -> Vec<u8> {
        // One page of black and white dots.
        picture_with(looks, &[1, 0, 1, 0], [1, 0, 1, 0])
    }

    /// The same as XWS writes it.
    pub fn older_picture(looks: u16) -> Vec<u8> {
        picture_with(looks, &[1, 0], [1, 0, 1, 0])
    }

    /// The same with the high half of its place and length first.
    pub fn high_first_picture(looks: u16) -> Vec<u8> {
        picture_with(looks, &[1, 0, 1, 0], [0, 1, 0, 1])
    }

    /// As XWS writes it, with the high half of every long number first.
    pub fn older_high_first_picture(looks: u16) -> Vec<u8> {
        picture_with(looks, &[0, 1], [0, 1, 0, 1])
    }

    /// The same with a name of a file to print instead, which the printer
    /// has or the desktop had.
    pub fn picture_from_a_file(name: &str, on_printer: bool) -> Vec<u8> {
        let mut tree = Tree::new();
        let bytes: Vec<u16> = name.as_bytes().chunks(2).map(|b| u16::from_be_bytes([b[0], b.get(1).copied().unwrap_or(0)])).collect();
        let name = tree.node(0, &[&[0, 0x100, name.len() as u16, 0, 0xFF, 1, name.len() as u16][..], &bytes].concat());
        picture_in(tree, [u16::from(on_printer) << 1, name], &[1, 0, 1, 0], [1, 0, 1, 0])
    }

    /// The same whose dots are in four colors, given by their Y, E and S. Those
    /// above have the numbers 2, 1, 0 and 0, those below 1, 2, 0 and 0.
    pub fn color_picture(looks: u16, colors: [[u16; 3]; 4]) -> Vec<u8> {
        let header = [&[2, 4, 1, 0][..], colors.map(|[y, e, s]| [y, e, s, 0]).as_flattened()].concat();
        picture_with(looks, &header, [1, 0, 1, 0])
    }

    /// The segment of a picture.
    const IMAGE: u16 = 10;
    /// The look of one as large as its place.
    const STRETCHED: u16 = 1 << 14;

    /// Two rows of four pixels.
    fn pixels(header: &[u16], index: [u16; 4], rows: [u16; 2]) -> Vec<u16> {
        let mut image = vec![0; 256];
        image[..4].copy_from_slice(&index);
        let point = if header[0] == 0 { [0, 254, 10, 64_640] } else { [254, 0, 64_640, 10] };
        image.extend([&[0x5BA0][..], &point, &point, &[4, 2, 16], header, &rows].concat());
        image
    }

    fn picture_with(looks: u16, header: &[u16], index: [u16; 4]) -> Vec<u8> {
        picture_in(Tree::new(), [looks, 0], header, index)
    }

    fn picture_in(mut tree: Tree, [looks, file]: [u16; 2], header: &[u16], index: [u16; 4]) -> Vec<u8> {
        let frame = tree.node(28, &[0, 0, 0, 0, 0, 0, 20, 12, 0, 0, 0, 0, 0, 0, looks, 0, IMAGE, 0, 0, 0, file, 0, 1, 0, 0, 0, 0, 0, 1, 0]);
        let anchor = tree.node(54, &[0, 0, 0, 0, 0, 0, 0, 100, 60, 0, 0, 0, 0, 0, 0, 0, 0, 0, frame]);
        let block = tree.node(53, &[0, 0, 0, 0, 5, 0, 0, 0, 0, 100, 0, 0, 0, 0, 0]);
        let image = pixels(header, index, [0x9000, 0x6000]);
        let page = tree.page(anchor);
        let text = text_of(&[(BLOCK, block, Vec::new())], 1, (LEFT, RIGHT_TAB), [0; 4]);
        stored(&[(0, &page), (1, &text), (IMAGE, &image)])
    }

    /// A frame 5 points right of and 2 below whose corner an equation begins,
    /// a fraction that has `ab` above a line of a thousand micas.
    pub fn equation() -> Vec<u8> {
        equation_at([5, 2])
    }

    pub fn equation_at(place: [u16; 2]) -> Vec<u8> {
        equation_of(place, None)
    }

    /// The fraction with its upper part below its line too, and that much
    /// lower.
    pub fn equation_over_itself(lower: u16) -> Vec<u8> {
        equation_of([5, 2], Some(lower))
    }

    fn equation_of([right, down]: [u16; 2], again: Option<u16>) -> Vec<u8> {
        const EQUATIONS: u16 = 3;
        let mut tree = Tree::new();
        let over = tree.node(60, &[0, 0, 0, 0, 1, 0, 0, 20, 10, 20, 10, 0, 0, 0x6000, 0]);
        let mut frame = [0; 30];
        [frame[6], frame[7], frame[20], frame[21], frame[26]] = [60, 40, right, down, 1];
        let mut zone = vec![0xA72E, 0x0300, 0, 0, 0, 0, 0, 1];
        let mut part = |kind: u16, [width, height]: [u16; 2], own: &[u16]| {
            let at = zone.len() as u16;
            zone.extend([&[own.len() as u16 + 12, 0, kind << 8, 0, width, 0, height, 0, 0, 0, 50, 0], own].concat());
            at << 3
        };
        let above = part(25, [350, 353], &[over, 0, 0, 0]);
        let below = if again.is_some() { part(25, [350, 353], &[over, 0, 0, 0]) } else { part(19, [1000, 353], &[0]) };
        let gap = again.map_or(0, |lower| lower.wrapping_sub(353));
        frame[18] = part(23, [1000, 800], &[above, below, 0, 0, gap, 0]);
        let frame = tree.node(61, &frame);
        let anchor = tree.node(54, &[0, 0, 0, 0, 0, 0, 0, 100, 60, 0, 0, 0, 0, 0, 0, 0, 0, 0, frame]);
        let page = tree.page(anchor);
        let text = text_of(&[(BLOCK, over, Vec::new()), (CHARACTERS, 1, text("|ab"))], 1, (LEFT, RIGHT_TAB), [0; 4]);
        stored(&[(0, &page), (1, &text), (EQUATIONS, &zone)])
    }

    /// A frame with a border of two points, wider than its column between
    /// margins of 10 points and 20.
    pub fn wide_frame() -> Vec<u8> {
        let mut tree = Tree::new();
        let frame = tree.node(35, &[0, 0, 0, 0, 0, 0, 100, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 1 << 12, 1, 0, 0x8000, 0, 0, 0]);
        let anchor = tree.node(54, &[0, 0, 0, 0, 0, 0, 0, 100, 20, 0, 10, 20, 0, 0, 0, 0, 0, 0, frame]);
        let block = tree.node(53, &[0, 0, 0, 0, 5, 0, 0, 0, 0, 100, 0, 0, 0, 0, 0]);
        with_text(tree.page(anchor), block, "", LEFT, 1)
    }

    /// A line of one point, and none.
    const THIN: u16 = 0;
    pub const NONE: u16 = 5 << 13;

    /// A document with a table 80 points wide in a frame with a border of
    /// two points, 5 points from the column's left. Its columns are 30 and
    /// 50 wide; the second is divided into 20 and 30 if `divided`. The
    /// headings take 10 points, the two rows 20 each, and the cell on the
    /// lower left has the text. `after` is the look of the first column's
    /// line and the first row's.
    pub fn table(content: &str, divided: bool, after: u16) -> Vec<u8> {
        table_of(content, divided, after, false, (80, 2, 1 << 12), THIN, [0; 3])
    }

    /// The table with the left cell in a row of its own within the row, as
    /// a divided column has it.
    pub fn row_in_row(content: &str) -> Vec<u8> {
        table_of(content, false, THIN, true, (80, 2, 1 << 12), THIN, [0; 3])
    }

    /// The table as older documents have it, with a border of its own in
    /// place of its frame's.
    pub fn bordered(border: u16) -> Vec<u8> {
        table_of("", false, NONE, false, (80, 2, 0), border, [0; 3])
    }

    /// The look of a dotted border.
    const DOTS: u16 = 3 << 12;

    /// The same in a frame with a dotted border of one point.
    pub fn bordered_within_dots(border: u16) -> Vec<u8> {
        table_of("", false, NONE, false, (80, 1, DOTS), border, [0; 3])
    }

    /// The same in a frame with a border of one line.
    pub fn bordered_within_a_line(border: u16, thickness: u16) -> Vec<u8> {
        table_of("", false, NONE, false, (80, thickness, 1 << 12), border, [0; 3])
    }

    /// The table in a frame 10 points too narrow for it.
    pub fn cut_table() -> Vec<u8> {
        table_of("", false, THIN, false, (70, 2, 1 << 12), THIN, [0; 3])
    }

    /// The table with room for a heading above all its columns, which is
    /// not shown.
    pub fn table_below_a_heading(room: u16) -> Vec<u8> {
        table_of("", true, 0, false, (80, 2, 1 << 12), THIN, [room, 0, 0])
    }

    /// The divided table with room above and below the headings of its parts.
    pub fn table_with_low_parts(above: u16, below: u16) -> Vec<u8> {
        table_of("", true, 0, false, (80, 2, 1 << 12), THIN, [0, above, below])
    }

    /// A table with a heading of 10 points and six rows of 15 on a page 120
    /// high, 10 below its top, for a paper of 70 with 10 left free above and
    /// below. The first row says "ab". `once` is for a heading that is
    /// above the first rows alone.
    pub fn long_table(once: bool) -> Vec<u8> {
        const REPEATED: u16 = 1 << 6;
        let mut tree = Tree::new();
        let heading = tree.node(47, &[0, 0, 0, 0, 0, 0, 0, 0, 0, 80, 10, 0, 0, 0, 0, 0, 0, 0, 0, THIN]);
        let column = tree.node(46, &[0, 0, 0, 0, 80, 10, heading, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, THIN]);
        let columns = tree.node(48, &[0, 0, 0, 0, 10, 80, column, 0, 0, 0, 0]);
        let cell = tree.node(50, &[0, 0, 0, 0, 1, 0, 0, 0, 0, 80, 12, 0, 0, 0, 0, 0, column, 0]);
        let mut held = vec![(columns, column), (column, heading)];
        let mut row = 0;
        let mut rows = Vec::new();
        for first in [0, 0, 0, 0, 0, cell] {
            row = tree.node(49, &[0, row, 0, 0, 15, 80, first, 0, 0, THIN]);
            rows.push(row);
        }
        held.push((row, cell));
        let list = tree.node(51, &[0, 0, 0, 0, 80, 90, row]);
        held.extend(rows.iter().map(|&row| (list, row)));
        let whole = tree.node(46, &[0, list, 0, 0, 80, 10, columns]);
        let table = tree.node(44, &[0, 0, 0, 0, 80, 100, whole, 0, THIN, if once { 0 } else { REPEATED }, 0, THIN]);
        let frame = tree.node(45, &[0, 0, 0, 0, 0, 0, 80, 100, 0, 0, 0, 0, 0, 0, table, 0, 0, 0, 0, 0, 1, NONE, 1, 0]);
        let anchor = tree.node(54, &[0, 0, 0, 0, 0, 0, 0, 100, 100, 0, 0, 0, 0, 0, 0, 0, 0, 0, frame]);
        let body = tree.node(2, &[0, 0, 0, 0, 100, 100, anchor]);
        let top = tree.node(3, &[0, body, 0, 0, 120, 10, 0]);
        let paper = tree.node(0, &[0, 0, 0, 120, 70, 0, 0, 0, 10, 10]);
        let style = tree.node(0, &[0, 0, paper]);
        let page = tree.node(6, &[0, 0, 0, 0, 120, 120, top, 0, 0, 0, 0, 0, style]);
        held.extend([(whole, columns), (table, whole), (table, list), (frame, table), (anchor, frame), (body, anchor), (page, top), (page, body)]);
        for (above, node) in held {
            const HEAD: usize = 2;
            tree.0[usize::from(node >> 3) + HEAD] = above;
        }
        tree.0[5] = tree.node(0, &[0, 0, 0, 0, 0, 0, 1, 0, page, 7]);
        with_text(tree.0, cell, "|ab", LEFT, 1)
    }

    fn table_of(content: &str, divided: bool, after: u16, inner: bool, (width, thickness, border): (u16, u16, u16), own: u16, [room, above, below]: [u16; 3]) -> Vec<u8> {
        let mut tree = Tree::new();
        // Each takes four words in front, for links nobody here follows
        // but the second, to its next neighbor.
        fn column(tree: &mut Tree, next: u16, width: u16, height: u16, columns: u16, look: u16) -> u16 {
            let heading = tree.node(47, &[0, columns, 0, 0, 0, 0, 0, 0, 0, width, 0, 0, 0, 0, 0, 0, 0, 0, 0, THIN]);
            tree.node(46, &[0, next, 0, 0, width, height, heading, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, look])
        }
        let columns = if divided {
            let last = column(&mut tree, 0, 30, 5, 0, THIN);
            let first = column(&mut tree, last, 20, 5, 0, THIN);
            tree.node(48, &[0, 0, 0, 0, 5, 50, first, 0, 0, above, below])
        } else {
            0
        };
        let right = column(&mut tree, 0, 50, 10, columns, THIN);
        let left = column(&mut tree, right, 30, 10, 0, after);
        let columns = tree.node(48, &[0, 0, 0, 0, 10, 80, left, 0, 0, 0, 0]);
        let cell = tree.node(50, &[0, 0, 0, 0, 1, 0, 0, 0, 0, 30, 12, 0, 0, 0, 0, 0, left, 0]);
        let held = if inner { tree.node(49, &[0, 0, 0, 0, 12, 30, cell, 0, 0, THIN]) } else { cell };
        let second = tree.node(49, &[0, 0, 0, 0, 20, 80, held, 0, 0, THIN]);
        let first = tree.node(49, &[0, second, 0, 0, 20, 80, 0, 0, 0, after]);
        let rows = tree.node(51, &[0, 0, 0, 0, 80, 40, first]);
        let whole = tree.node(46, &[0, rows, 0, 0, 80, 10 + room, columns]);
        let table = tree.node(44, &[0, 0, 0, 0, 80, 50 + room, whole, 0, own, 0, 0, THIN]);
        let frame = tree.node(45, &[0, 0, 0, 0, 5, 0, width, 50 + room, 0, 0, 0, 0, 0, 0, table, 0, 0, 0, 0, 0, thickness, border, 1, 0]);
        let anchor = tree.node(54, &[0, 0, 0, 0, 0, 0, 0, 100, 50, 0, 0, 0, 0, 0, 0, 0, 0, 0, frame]);
        with_text(tree.page(anchor), cell, content, LEFT, 1)
    }

    /// A document with a frame of 100 points by 60, one down from the
    /// column's top, with drawn shapes in it: the class of each and its
    /// record, from its place on.
    pub fn drawing(shapes: &[(u16, Vec<u16>)]) -> Vec<u8> {
        framed(shapes, None, HIDDEN)
    }

    /// The looks, step and first point of a frame's grid that is not shown.
    const HIDDEN: [u16; 4] = [0x8000, 8, 0, 0];

    /// The same with a grid.
    pub fn grid(shapes: &[(u16, Vec<u16>)], grid: [u16; 4]) -> Vec<u8> {
        framed(shapes, None, grid)
    }

    /// The same, with the shapes in a chart of this class.
    pub fn chart(class: u16, shapes: &[(u16, Vec<u16>)]) -> Vec<u8> {
        framed(shapes, Some(class), HIDDEN)
    }

    pub fn framed(shapes: &[(u16, Vec<u16>)], chart: Option<u16>, grid: [u16; 4]) -> Vec<u8> {
        let mut tree = Tree::new();
        let mut next = 0;
        for (class, record) in shapes.iter().rev() {
            let (place, rest) = record.split_at(4);
            next = tree.node(*class, &[&[0, next, 0, 0], place, &[0; 6], rest].concat());
        }
        if let Some(class) = chart {
            next = tree.node(class, &[0, 0, 0, 0, 0, 0, 100, 59, 0, 0, 0, 0, 0, 0, next]);
        }
        let frame = tree.node(35, &[&[0, 0, 0, 0, 0, 1, 100, 59, 0, 0, 0, 0, 0, 0, next, 0, 0, 0, 0, 0, 0, 0, 0, 0], &grid[..]].concat());
        let anchor = tree.node(54, &[0, 0, 0, 0, 0, 0, 0, 100, 60, 0, 0, 0, 0, 0, 0, 0, 0, 0, frame]);
        let block = tree.node(53, &[0, 0, 0, 0, 5, 0, 0, 0, 0, 100, 0, 0, 0, 0, 0]);
        with_text(tree.page(anchor), block, "", LEFT, 1)
    }

    /// The same with a text frame, whose text begins at its margins.
    pub fn text_frame(looks: u16, content: &str) -> Vec<u8> {
        let mut tree = Tree::new();
        let holder = tree.node(53, &[0, 0, 0, 0, 1, 0, 0, 0, 0, 50, 12, 0, 0, 0, 0]);
        let text_frame = tree.node(43, &[0, 0, 0, 0, 10, 10, 60, 30, 0, 0, 0, 0, 0, 0, holder, looks, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]);
        let frame = tree.node(35, &[&[0, 0, 0, 0, 0, 1, 100, 59, 0, 0, 0, 0, 0, 0, text_frame, 0, 0, 0, 0, 0, 0, 0, 0, 0], &HIDDEN[..]].concat());
        let anchor = tree.node(54, &[0, 0, 0, 0, 0, 0, 0, 100, 60, 0, 0, 0, 0, 0, 0, 0, 0, 0, frame]);
        with_text(tree.page(anchor), holder, content, LEFT, 1)
    }

    /// Shapes of our own test documents, each with its name, class, record and
    /// the pixels GVWin 2.2 drew for it: rows from 8 above and left of its box.
    pub fn real_shapes() -> Vec<(&'static str, u16, Vec<u16>, Vec<&'static str>)> {
        include_str!("tests/shapes.txt").split("\n\n").map(|shape| {
            let mut lines = shape.lines();
            let (name, class) = lines.next().unwrap().split_once(": ").unwrap();
            let record = lines.next().unwrap().split(' ').map(|word| word.parse().unwrap()).collect();
            (name, class.parse().unwrap(), record, lines.collect())
        }).collect()
    }

    /// All of them in one document.
    pub fn shapes() -> Vec<u8> {
        drawing(&real_shapes().into_iter().map(|(_, class, record, _)| (class, record)).collect::<Vec<_>>())
    }

    /// The numbers of a drawing as it keeps them, low word first.
    fn reals(values: &[f32]) -> Vec<u16> {
        values.iter().flat_map(|v| long(v.to_bits() as usize)).collect()
    }

    /// How a drawing's shapes look from one of them on: black areas, or gray
    /// ones, without an outline.
    pub const BLACK: u16 = 0xFFFE;
    pub const GRAY: u16 = 0x7FFF;

    /// A shape of a drawing, by the corners it touches in points from the
    /// lower left of a frame of 100 by 59.
    #[derive(Clone)]
    pub enum Form {
        Area { dark: u16, corners: [f32; 6] },
        /// Only the black outline of one, as wide as this.
        Outline { corners: [f32; 6], width: f32 },
        /// A point of any color, as wide as this.
        Point { dark: u16, at: [f32; 2], width: f32 },
        /// A black line. Its last end has a tip of any look, as large as the
        /// line is wide. It has dashes if they have a length.
        Line { ends: [f32; 4], width: f32, tip: u8, dash: f32 },
        /// A closed outline of a line and of half of an ellipse, with a line
        /// around it as wide as `line`, or none.
        Half { corners: [f32; 6], from: [f32; 2], to: [f32; 2], turned: bool, line: f32 },
        /// An open part of an ellipse, one point wide. It has dashes if they
        /// have a length.
        Arc { corners: [f32; 6], from: [f32; 2], to: [f32; 2], dash: f32 },
        /// Where the text "ab" stands.
        Text([f32; 4]),
        /// The same with a black border, two points wide.
        Framed([f32; 4]),
        /// Where a picture, all black, stands.
        Image([f32; 4]),
    }

    /// The grid of a drawing. Its dots are 10 points apart.
    #[derive(Clone, Copy, PartialEq, Eq)]
    pub enum Grid {
        None,
        Hidden,
        /// Shown, but what is drawn does not keep to it.
        Loose,
        Shown,
        /// Its two axes alone, with steps too small for a grid.
        Axes,
    }

    /// A drawing of Pro Illustrator, in a segment of any number.
    pub fn illustration(segment: u16, forms: &[Form], grid: Grid) -> Vec<u8> {
        drawn_in(55, segment, forms, grid, MIDDLE)
    }

    /// An empty drawing with its pin at this place.
    pub fn pinned(pin: [f32; 2]) -> Vec<u8> {
        drawn_in(55, 4, &[], Grid::Hidden, pin)
    }

    const MIDDLE: [f32; 2] = [50.0, 30.0];

    /// A diagram of DocuTeam.
    pub fn diagram(forms: &[Form]) -> Vec<u8> {
        drawn_in(58, 4, forms, Grid::None, MIDDLE)
    }

    /// The drawing in a frame of the class given.
    fn drawn_in(class: u16, segment: u16, forms: &[Form], grid: Grid, pin: [f32; 2]) -> Vec<u8> {
        let mut tree = Tree::new();
        let block = tree.node(56, &[0, 0, 0, 0, 5, 0, 0, 0, 0, 40, 20, 0, 0, 0, 0]);
        let label = tree.node(57, &[0, 0, 0, 0, block, 0]);
        let image = tree.node(28, &[0, 0, 0, 0, 0, 0, 20, 12, 0, 0, 0, 0, 0, 0, STRETCHED, 0, IMAGE, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0]);
        let held = tree.node(62, &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, image]);
        let frame = tree.node(class, &[0, 0, 0, 0, 0, 1, 100, 59, 0, 0, 0, 0, 0, 0, 1, label, 0, 0, 0, 0, 0, 0, 0, 0]);
        let anchor = tree.node(54, &[0, 0, 0, 0, 0, 0, 0, 100, 60, 0, 0, 0, 0, 0, 0, 0, 0, 0, frame]);
        let holder = tree.node(53, &[0, 0, 0, 0, 5, 0, 0, 0, 0, 100, 0, 0, 0, 0, 0]);
        let zone = tree.page(anchor);

        const MICAS_IN_A_POINT: f32 = 2540.0 / 72.0;
        let mut words = vec![0; 46];
        words[24..26].copy_from_slice(&reals(&[MICAS_IN_A_POINT]));
        words[28..40].copy_from_slice(&reals(&[0.0, 0.0, 100.0, 59.0, pin[0], pin[1]]));
        let step = if grid == Grid::Axes { 1.0 } else { 10.0 };
        words[4..8].copy_from_slice(&reals(&[step, step]));
        words[44] = if grid == Grid::Axes { 0x4000 } else { 0 };
        words[22] = match grid {
            Grid::None | Grid::Hidden => 0,
            Grid::Loose => 0x80,
            Grid::Shown | Grid::Axes => 0xC80,
        };
        words[43] = if grid == Grid::None { 0 } else { 0x8000 };
        let mut last = 0;
        for form in forms {
            // Its looks first: the inside, no outline, and the point's.
            let (dark, width) = match form {
                Form::Area { dark, .. } => (*dark, 1.0),
                Form::Point { dark, width, .. } => (*dark, *width),
                Form::Outline { .. } | Form::Line { .. } | Form::Arc { .. } | Form::Half { .. } => (BLACK, 1.0),
                Form::Text(_) | Form::Framed(_) | Form::Image(_) => (0, 1.0),
            };
            let stroke = match form {
                Form::Line { width, dash, .. } => Some((*width, *dash)),
                Form::Outline { width, .. } => Some((*width, 0.0)),
                Form::Framed(_) => Some((2.0, 0.0)),
                Form::Half { line, .. } if *line > 0.0 => Some((*line, 0.0)),
                Form::Arc { dash, .. } => Some((1.0, *dash)),
                _ => None,
            };
            let outline = match stroke {
                Some((width, dash)) => {
                    let at = words.len();
                    words.extend([&[0, 1][..], &reals(&[dash; 2]), &[0]].concat());
                    [&[if dash > 0.0 { 0x2002 } else { 0x2000 }][..], &reals(&[width]), &long(at), &[BLACK, 0, 0]].concat()
                }
                None => [vec![0x2001], reals(&[1.0]), vec![0; 5]].concat(),
            };
            let tip = if let Form::Line { tip, .. } = form { *tip } else { 0 };
            let looks = [
                [vec![0x4000, dark, 0, 0], vec![0x5555; 2]].concat(),
                outline,
                [vec![0x300C, u16::from(tip)], reals(&[1.0; 2])].concat(),
                [vec![0x1000, 0x0100], reals(&[width]), vec![dark, 0, 0]].concat(),
            ];
            let mut next = 0;
            for look in looks {
                let at = words.len();
                words.extend([&long(next)[..], &look].concat());
                next = at;
            }
            let (class, record) = match form {
                Form::Area { corners, .. } | Form::Outline { corners, .. } => (3, reals(corners)),
                Form::Point { at, .. } => (0, reals(at)),
                Form::Line { ends, .. } => (1, reals(ends)),
                Form::Text(corners) | Form::Framed(corners) => (10, [reals(corners), vec![label]].concat()),
                Form::Image(corners) => (11, [reals(corners), vec![held]].concat()),
                Form::Arc { corners, from, to, .. } => {
                    let arc = words.len();
                    words.extend([&[0; 2][..], &reals(to), &[3], &reals(corners), &[0]].concat());
                    (4, [reals(from), long(arc).to_vec()].concat())
                }
                Form::Half { corners, from, to, turned, .. } => {
                    let line = words.len();
                    words.extend([&[0; 2][..], &reals(from), &[0]].concat());
                    let arc = words.len();
                    words.extend([&long(line)[..], &reals(to), &[3], &reals(corners), &[u16::from(*turned) << 15]].concat());
                    (5, long(arc).to_vec())
                }
            };
            let at = words.len();
            words[last..last + 2].copy_from_slice(&long(at));
            words.extend([&[0; 2][..], &long(next), &[0, 0, class], &record].concat());
            last = at;
        }
        let pages = words.len().div_ceil(256);
        let mut all = vec![0x042A, 3, 1, 0];
        all.resize(256, 0);
        all.extend([1, 1, 2, 0, pages as u16, 0]);
        all.resize(512, 0);
        all.extend(words);
        all.resize((2 + pages) * 256, 0);
        let runs = [(BLOCK, holder, Vec::new()), (BLOCK, block, Vec::new()), (CHARACTERS, 1, text("ab"))];
        stored(&[(0, &zone), (1, &text_of(&runs, 1, (LEFT, RIGHT_TAB), [0; 4])), (segment, &all), (IMAGE, &pixels(&[1, 0, 1, 0], [1, 0, 1, 0], [0xF000; 2]))])
    }

    /// The pictures of small points, each a line down its left side.
    pub fn points() -> Vec<u8> {
        [0x80, 0].repeat(27 * 16 * 17 / 2)
    }

    /// A drawing of one shape of every kind.
    pub fn every_form() -> Vec<u8> {
        let corners = [10.0, 40.0, 30.0, 42.0, 32.0, 20.0];
        let half = Form::Half { corners, from: [10.0, 30.0], to: [31.0, 31.0], turned: true, line: 0.0 };
        let forms = [Form::Area { dark: GRAY, corners }, Form::Point { dark: BLACK, at: [50.0, 30.0], width: 9.0 }, half, Form::Text([30.0, 40.0, 70.0, 20.0]), Form::Image([40.0, 50.0, 60.0, 38.0])];
        illustration(4, &forms, Grid::Shown)
    }

    /// Joins the page tree with the text of one of its blocks.
    fn with_text(zone: Vec<u16>, block: u16, content: &str, look: u8, family: u16) -> Vec<u8> {
        with_runs(zone, &[(BLOCK, block, Vec::new()), (CHARACTERS, 1, text(content))], family, (look, RIGHT_TAB), [0; 4])
    }

    /// The kinds of runs a page of text is divided into.
    const CHARACTERS: u16 = 0;
    const END: u16 = 2;
    const MARK: u16 = 3;
    const BLOCK: u16 = 7;

    pub const RIGHT_TAB: u8 = 2;
    pub const DECIMAL_TAB: u8 = 3;

    /// A document of runs of text in style 1, which is plain, or 2, which
    /// has these other bits in its size and look, double underline, color
    /// and highlight.
    pub fn styled(runs: &[(u16, &str)], tab: u8, other: [u16; 4]) -> Vec<u8> {
        styled_in(100, runs, tab, other)
    }

    /// The same in a block of any width.
    pub fn styled_in(width: u16, runs: &[(u16, &str)], tab: u8, other: [u16; 4]) -> Vec<u8> {
        let mut tree = Tree::new();
        let block = tree.node(53, &[0, 0, 0, 0, 5, 0, 0, 0, 0, width, 60, 0, 0, 0, 0]);
        let mut all = vec![(BLOCK, block, Vec::new())];
        all.extend(runs.iter().map(|&(style, content)| (CHARACTERS, style, text(content))));
        with_runs(tree.page(block), &all, 1, (LEFT, tab), other)
    }

    /// A paragraph with the number of a footnote, "xy", after its "ab", that
    /// goes on in a second block after "c d ".
    pub fn footnote() -> Vec<u8> {
        let mut tree = Tree::new();
        let below = tree.node(53, &[0, 0, 0, 30, 1, 0, 0, 0, 0, 100, 30, 0, 0, 0, 0]);
        let block = tree.node(53, &[0, below, 0, 0, 5, 0, 0, 0, 0, 100, 30, 0, 0, 0, 0]);
        let number = tree.node(63, &[0, 0, 2, 0, 0, 0, 0, 0x7879]);
        let mut record = vec![6, 0x18, 0, 0];
        record.extend(number.to_be_bytes());
        let runs = [
            (BLOCK, block, Vec::new()),
            (CHARACTERS, 1, text("|ab")),
            (MARK, 1, vec![0x11]),
            (CHARACTERS, 0, record),
            (CHARACTERS, 1, text("c d ")),
            (BLOCK, below, Vec::new()),
            (CHARACTERS, 1, text("ef")),
        ];
        with_runs(tree.page(block), &runs, 1, (JUSTIFIED, RIGHT_TAB), [0; 4])
    }

    /// A paragraph in a block that counts so many lines, and what the block
    /// below it holds.
    pub fn flowing(content: &str, lines: u16, next: &str) -> Vec<u8> {
        divided(content, lines, 0, &[], next)
    }

    /// The same where the upper block ends with an anchor.
    pub fn flowing_with_an_anchor(content: &str, lines: u16, next: &str) -> Vec<u8> {
        let mut tree = Tree::new();
        let below = tree.node(53, &[0, 0, 0, 30, 1, 0, 0, 0, 0, 100, 30, 0, 0, 0, 0]);
        let block = tree.node(53, &[0, below, 0, 0, lines, 0, 0, 0, 0, 100, 30, 0, 0, 0, 0]);
        let runs = [(BLOCK, block, Vec::new()), (CHARACTERS, 1, text(content)), (MARK, 1, vec![0x11]), (BLOCK, below, Vec::new()), (CHARACTERS, 1, text(next))];
        with_runs(tree.page(block), &runs, 1, (JUSTIFIED, RIGHT_TAB), [0; 4])
    }

    /// A paragraph that ends its page with an anchor whose frame is not on it.
    pub fn before_a_moved_frame(content: &str, lines: u16) -> Vec<u8> {
        let mut tree = Tree::new();
        let below = tree.node(53, &[0, 0, 0, 30, 1, 0, 0, 0, 0, 100, 30, 0, 0, 0, 0]);
        let block = tree.node(53, &[0, 0, 0, 0, lines, 0, 0, 0, 0, 100, 60, 0, 0, 0, 0]);
        let held = tree.node(4, &[0, 0, 0, 0, 60, 100, block]);
        tree.0[usize::from(block >> 3) + 2] = held;
        let frame = tree.node(54, &[0; 19]);
        let mut record = vec![4, 3];
        record.extend(frame.to_be_bytes());
        let runs = [
            (BLOCK, block, Vec::new()),
            (CHARACTERS, 1, text(content)),
            (MARK, 1, vec![0x11]),
            (CHARACTERS, 0, record),
            (BLOCK, below, Vec::new()),
            (CHARACTERS, 1, text("|ef")),
        ];
        with_runs(tree.page(held), &runs, 1, (JUSTIFIED, RIGHT_TAB), [0; 4])
    }

    /// The same with a mark at the beginning of the block below.
    pub fn flowing_to_a_mark(content: &str, lines: u16, next: &str) -> Vec<u8> {
        divided(content, lines, 0, &[(MARK, 1, vec![0x11])], next)
    }

    /// The same where the block below keeps the indent of the first stop,
    /// or of none.
    pub fn flowing_from_a_stop(content: &str, kept: bool, next: &str) -> Vec<u8> {
        divided(content, 1, u16::from(kept) << 5, &[], next)
    }

    fn divided(content: &str, lines: u16, stop: u16, marks: &[(u16, u16, Vec<u8>)], next: &str) -> Vec<u8> {
        let mut tree = Tree::new();
        let below = tree.node(53, &[0, 0, 0, 30, 1, 0, 0, 0, 0, 100, 30, 0, 0, stop, 0]);
        let block = tree.node(53, &[0, below, 0, 0, lines, 0, 0, 0, 0, 100, 30, 0, 0, 0, 0]);
        let mut runs = vec![(BLOCK, block, Vec::new()), (CHARACTERS, 1, text(content)), (BLOCK, below, Vec::new())];
        runs.extend_from_slice(marks);
        runs.push((CHARACTERS, 1, text(next)));
        with_runs(tree.page(block), &runs, 1, (JUSTIFIED, RIGHT_TAB), [0; 4])
    }

    fn with_runs(zone: Vec<u16>, runs: &[(u16, u16, Vec<u8>)], family: u16, looks: (u8, u8), other: [u16; 4]) -> Vec<u8> {
        stored(&[(0, &zone), (1, &text_of(runs, family, looks, other))])
    }

    fn text_of(runs: &[(u16, u16, Vec<u8>)], family: u16, (look, tab): (u8, u8), other: [u16; 4]) -> Vec<u16> {
        // The header and tables take the first page, the text the second.
        let mut words = vec![0; 512];
        let shape: [u8; 20] = [19, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, look, 0, 0, 160, 1, 0x90 | tab, 0];
        let mut plain = [0; 16];
        plain[..4].copy_from_slice(&face(family));
        plain[4..8].copy_from_slice(&[1, 0x8000, 1, 1]);
        let mut changed = plain;
        let [size, double, color, highlight] = other;
        changed[0] |= size;
        changed[3] |= double;
        changed[4] += color;
        changed[5] ^= highlight;
        let mut at = 32;
        let mut table = |header: usize, content: &[u16]| {
            words[header..header + 2].copy_from_slice(&long(at));
            words[at..at + content.len()].copy_from_slice(content);
            at += content.len();
            words[header + 2..header + 4].copy_from_slice(&long(at));
        };
        table(8, &[0, 10]);
        table(10, &shape.chunks(2).map(|b| u16::from(b[0]) << 8 | u16::from(b[1])).collect::<Vec<_>>());
        // White, black, pink and gray.
        table(12, &[10_000, 0, 0, 0, 0, 0, 0, 0, 8000, 1500, 0, 0, 5000, 0, 0, 0]);
        table(14, &[plain, changed].concat());
        table(20, &[1, 0, 0, 0]);
        words[0] = 0x4475;
        words[1] = 9;
        words[2] = 1;
        let (mut content, mut entry) = (Vec::new(), 256 + 250);
        for (kind, what, bytes) in runs.iter().chain([&(END, 0, Vec::new())]) {
            content.extend(bytes);
            words[entry..entry + 4].copy_from_slice(&[content.len() as u16, *kind, *what, 1]);
            entry -= 4;
        }
        words[256 + 254] = entry as u16 + 4 - 256;
        for (i, b) in content.chunks(2).enumerate() {
            words[256 + i] = u16::from(b[0]) << 8 | u16::from(*b.get(1).unwrap_or(&0));
        }
        words
    }

    /// The document as GlobalView for X writes it: numbers with their high
    /// word first, counting bytes. Its text is one page long.
    pub fn in_bytes(document: &[u8]) -> Vec<u8> {
        let mut words: Vec<u16> = document.chunks(2).map(|b| u16::from(b[0]) << 8 | u16::from(b[1])).collect();
        let zone = usize::from(words[3]);
        let text = &mut words[256 + (zone / 2).next_multiple_of(256)..];
        text[1] = 10;
        let [paragraphs, order] = [8, 20].map(|table| usize::from(text[table]));
        text[paragraphs + 1] *= 2;
        text.swap(order, order + 1);
        for at in [8, 10, 12, 14, 16, 20, 22] {
            text[at] *= 2;
            text.swap(at, at + 1);
        }
        text[256 + 254] *= 2;
        text.swap(256 + 254, 256 + 255);
        words.into_iter().flat_map(u16::to_be_bytes).collect()
    }

    /// What `document` makes with this content, looks `LEFT` and family 1,
    /// as ViewPoint 2 writes it.
    pub fn older(content: &str) -> Vec<u8> {
        older_in(&[(CHARACTERS, 1, text(content))], Held::Text)
    }

    /// Where the text of an older footnote's number, "xy", is stored.
    const NUMBER: u16 = 190;

    /// The same with the number of a footnote after its text.
    pub fn older_footnote(content: &str) -> Vec<u8> {
        older_in(&[(CHARACTERS, 1, text(content)), (MARK, 1, vec![0x11]), (CHARACTERS, 0, vec![6, 0x18, 0, 0, 0, NUMBER as u8])], Held::Text)
    }

    /// What `illustration` makes with a black square from 10 to 30 points
    /// from the left and 20 to 40 up, as Pro Illustrator 2 writes it.
    pub fn older_illustration(grid: Grid) -> Vec<u8> {
        older_drawing(&[Form::Area { dark: BLACK, corners: [10.0, 40.0, 30.0, 40.0, 30.0, 20.0] }], grid)
    }

    /// A drawing of Pro Illustrator 2. It takes no text, picture or half of an
    /// ellipse, a line has square ends, and a point has its look in place of
    /// its color.
    pub fn older_drawing(forms: &[Form], grid: Grid) -> Vec<u8> {
        const MICAS_IN_A_POINT: f32 = 2540.0 / 72.0;
        let mut store = vec![0xA72E, 0x200, 1, 0, 0, 0, 0, 0x40];
        // Each stands after what it names, at a multiple of eight.
        let mut part = |data: &[u16]| {
            store.resize(store.len().next_multiple_of(8), 0);
            let at = store.len() as u16;
            store.extend([&[data.len() as u16 + 1], data].concat());
            at << 3
        };
        let first = forms.iter().rev().fold(0, |next, form| {
            let mut line = |width: f32, dash: f32| {
                let dashes = if dash > 0.0 { part(&[&[0, 1][..], &reals(&[dash; 2]), &[0]].concat()) } else { 0 };
                let ends = part(&[&[0, 0x3C00, 0][..], &reals(&[1.0; 2])].concat());
                part(&[&[ends, if dash > 0.0 { 0x2200 } else { 0x2000 }][..], &reals(&[width]), &[dashes, BLACK]].concat())
            };
            let (looks, class, record) = match form {
                Form::Area { dark, corners } => {
                    let no_outline = part(&[0, 0x2500, 0, 0x3F80, 0, 0xFFFE]);
                    (part(&[no_outline, 0x4400, *dark, 0x5555, 0x5555]), 3, reals(corners))
                }
                Form::Outline { corners, width } => (line(*width, 0.0), 3, reals(corners)),
                Form::Line { ends, width, dash, .. } => (line(*width, *dash), 1, reals(ends)),
                Form::Point { dark, at, width } => (part(&[&[0, 0x1000 | dark << 4][..], &reals(&[*width]), &[BLACK]].concat()), 0, reals(at)),
                Form::Arc { corners, from, to, dash } => {
                    let looks = line(1.0, *dash);
                    let arc = part(&[&reals(to)[..], &[0, 0, 3], &reals(corners), &[0]].concat());
                    (looks, 4, [reals(from), vec![arc]].concat())
                }
                Form::Half { .. } | Form::Text(_) | Form::Framed(_) | Form::Image(_) => panic!("not in an older drawing"),
            };
            part(&[&[next, looks, 0, 0, class][..], &record].concat())
        });
        // They are in a cluster in a frame.
        let cluster = part(&[0, 0, 0, 0, 7, 0, first]);
        let (kind, looks) = if grid == Grid::Axes { (1, 0xC80) } else { (4, 0) };
        let steps = reals(&[1.0, 1.0]);
        let frame = part(&[&[cluster, 0, kind], &reals(&[MICAS_IN_A_POINT])[..], &[0], &reals(&[0.0, 0.0, 100.0, 59.0, 50.0, 30.0]), &[0; 14], &steps, &[0; 14], &[looks]].concat());
        let root = part(&[0x042A, 2, frame]);
        store[3] = root;
        older_in(&[(CHARACTERS, 1, text("ab"))], Held::Drawing(&store))
    }

    /// Its text in a block as wide and as high as the text, stored as 100
    /// points by 60, alone or in a frame with a border of two points.
    pub fn older_fitted(content: &str, framed: bool) -> Vec<u8> {
        older_in(&[(CHARACTERS, 1, text(content))], if framed { Held::Frame } else { Held::Fitted })
    }

    /// The framed text, at the right.
    pub fn older_at_the_right(content: &str) -> Vec<u8> {
        older_in(&[(CHARACTERS, 1, text(content))], Held::AtTheRight)
    }

    /// The framed text, its frame in the middle of the column.
    pub fn older_in_the_middle(content: &str) -> Vec<u8> {
        older_in(&[(CHARACTERS, 1, text(content))], Held::InTheMiddle)
    }

    /// The framed text in a block with no width, stored with no height.
    pub fn older_without_width(content: &str) -> Vec<u8> {
        older_in(&[(CHARACTERS, 1, text(content))], Held::NoWidth)
    }

    /// Its text in the only cell of a table, whose row is stored as if it had
    /// two lines.
    pub fn older_table(content: &str) -> Vec<u8> {
        older_in(&[(CHARACTERS, 1, text(content))], Held::Table)
    }

    /// Its text above a frame, in a block stored higher than the text.
    pub fn older_above_a_frame(content: &str) -> Vec<u8> {
        older_in(&[(CHARACTERS, 1, text(content))], Held::AboveAFrame)
    }

    /// A framed equation, which is the letter of an integral and "xy".
    pub fn older_equation() -> Vec<u8> {
        older_in(&[(CHARACTERS, 1, text("ab"))], Held::Equation)
    }

    /// What the column of an older document holds.
    #[derive(Clone, Copy, PartialEq)]
    enum Held<'a> {
        Text,
        Fitted,
        Frame,
        AtTheRight,
        /// The frame, in the middle of its column.
        InTheMiddle,
        NoWidth,
        Drawing(&'a [u16]),
        Equation,
        /// A table with one row, stored 24 points high.
        Table,
        /// A text as high as itself, stored as 60, above an empty frame.
        AboveAFrame,
    }

    fn older_in(content: &[(u16, u16, Vec<u8>)], held: Held<'_>) -> Vec<u8> {
        const ROOT: u16 = 200;
        let mut zone = vec![0, ROOT, 0xA57E];
        let mut node = |class: u16, data: &[u16]| {
            let at = zone.len() as u16 + 1;
            zone.extend([(data.len() as u16 + 2) * 2, class]);
            zone.extend(data);
            at
        };
        const FITTED: u16 = 0x6000;
        let mut table = 0;
        let mut above = Vec::new();
        let looks = if matches!(held, Held::Fitted | Held::Frame | Held::AtTheRight | Held::InTheMiddle | Held::AboveAFrame) { FITTED } else { 0 };
        const FRAMED: [u16; 11] = [0, 0, 0, 0, 0, 80, 24, 0, 0, 0, 0];
        let block = match held {
            Held::Table => {
                let column = node(46, &[0, 0, 0, 80, 0]);
                let cell = node(50, &[0, 0, 0, 2, 0, 0, 0, 0, 80, 24, 0, 0, 0, column, 0]);
                let row = node(49, &[0, 0, 0, 24, 80, cell, 0, 0, 0]);
                let rows = node(51, &[0, 0, 0, 80, 24, row]);
                let columns = node(48, &[0, 0, 0, 0, 80, column]);
                let whole = node(46, &[0, rows, 0, 80, 0, columns]);
                table = node(44, &[0, 0, 0, 80, 24, whole, 0, 0, 0, 0, 0]);
                above.extend([(cell, row), (row, rows), (rows, table), (whole, table)]);
                cell
            }
            Held::AboveAFrame => {
                let frame = node(43, &[&FRAMED[..], &[0, 0, 0, 0, 2, 0x1100]].concat());
                let below = node(54, &[0, 0, 0, 0, 0, 0, 100, 24, 0, 0, 0, 0, 0, 0, 0, 0, frame, 0]);
                node(53, &[0, below, 0, 1, 0, 0, 0, 0, 100, 60, 0, 0, looks, 0])
            }
            Held::NoWidth => node(53, &[0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0x2000, 0]),
            _ => node(53, &[0, 0, 0, 5, 0, 0, 0, 0, 100, 60, 0, 0, looks, 0]),
        };
        let frame = match held {
            Held::Text | Held::Fitted | Held::AboveAFrame => None,
            Held::Table => Some(node(45, &[&FRAMED[..], &[table, 0, 0, 0, 2, 0x1100]].concat())),
            Held::Frame | Held::AtTheRight | Held::InTheMiddle | Held::NoWidth => Some(node(43, &[0, 0, 0, 0, 0, 108, 68, 0, 0, 0, 0, block, 0, 0, 0, 2, 0x1100])),
            Held::Equation => {
                let last = node(7, &[0, 0, 0, u16::from(b'y'), 0x420A]);
                let first = node(7, &[0, last, 0, u16::from(b'x'), 0x420A]);
                let sign = node(25, &[0, first, 0, u16::from(b'S'), 0x420A, 6 << 8 | 7, 0, 0]);
                let field = node(11, &[0, 0, 0, sign, 18, 12, 10 << 6, 20, 5]);
                let whole = node(10, &[0, 0, 0, 2 << 8, 100, 40, field]);
                Some(node(13, &[&FRAMED[..], &[whole, 0, 0, 0, 2, 0x1100]].concat()))
            }
            Held::Drawing(_) => Some(node(55, &[0, 0, 0, 0, 1, 100, 59, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])),
        };
        above.extend(frame.map(|frame| (table, frame)).filter(|_| held == Held::Table));
        let side = if held == Held::InTheMiddle { 0x7000 } else { 0 };
        let within = frame.map_or(block, |frame| node(54, &[0, 0, 0, 0, 0, side, 100, 60, 0, 0, 0, 0, 0, 0, 0, 0, frame, 0]));
        above.extend(frame.map(|frame| (frame, within)).filter(|_| held == Held::InTheMiddle));
        let column = node(2, &[0, 0, 0, 100, 60, within]);
        let side = node(3, &[0, column, 0, 10, 60, 0]);
        let body = node(4, &[0, 0, 0, 60, 120, side]);
        let top = node(3, &[0, body, 0, 120, 10, 0]);
        let page = node(6, &[0, 0, 0, 120, 80, top]);
        for (below, above) in above {
            zone[usize::from(below) + 1] = above;
        }
        zone.resize(NUMBER.into(), 0);
        zone.extend([2, 0x100, 2, 0xFF, 2, 0x7879]);
        zone.resize(ROOT.into(), 0);
        zone.extend([120, 0, 80, 0, 0, 1, 1, page, 7]);

        let mut words = vec![0; 512];
        let [f0, f1, f2, f3] = face(1);
        let tables: [&[u16]; 7] = [
            &[0],
            &[0, 9],
            &[17 << 8 | 0xFE, 0, 0, 0, 0, u16::from(if held == Held::AtTheRight { AT_THE_RIGHT } else { LEFT }), 0, 160 << 8 | 1, 0x92 << 8],
            &[f0, f1 | 0x8001, f2 | 1, f3, 0xFE],
            &[],
            &[],
            &[1, 0],
        ];
        words[..4].copy_from_slice(&[0x4475, 5, 1, 1]);
        let mut at = 24;
        for (i, table) in tables.iter().enumerate() {
            words[16 + i] = at as u16;
            words[at..at + table.len()].copy_from_slice(table);
            at += table.len();
        }
        words[16 + tables.len()] = at as u16;
        // A run is its end and kind, its look or block, and its paragraph.
        let (mut bytes, mut entry) = (Vec::new(), 256 + 255);
        for (kind, what, run) in [(BLOCK, block, Vec::new())].iter().chain(content).chain([&(END, 0, Vec::new())]) {
            bytes.extend(run);
            entry -= 3;
            words[entry..entry + 3].copy_from_slice(&[kind << 10 | bytes.len() as u16, *what, 1]);
        }
        words[256 + 255] = entry as u16 - 256;
        for (word, b) in words[256..].iter_mut().zip(bytes.chunks(2)) {
            *word = u16::from(b[0]) << 8 | u16::from(*b.get(1).unwrap_or(&0));
        }
        let drawings = match held {
            Held::Drawing(store) => Some((8, store)),
            Held::Text | Held::Fitted | Held::Frame | Held::AtTheRight | Held::InTheMiddle | Held::NoWidth | Held::Table | Held::AboveAFrame | Held::Equation => None,
        };
        stored(&[(0, &zone[..]), (1, &words[..])].into_iter().chain(drawings).collect::<Vec<_>>())
    }

    pub fn stored(segments: &[(u16, &[u16])]) -> Vec<u8> {
        let mut out = vec![segments.len() as u16];
        for (id, words) in segments {
            let len = words.len() * 2;
            out.extend([*id, (len >> 16) as u16, len as u16]);
        }
        out.resize(256, 0);
        for (_, words) in segments {
            out.extend(*words);
            out.resize(out.len().next_multiple_of(256), 0);
        }
        out.into_iter().flat_map(u16::to_be_bytes).collect()
    }

    /// The character sets of a usual font: the letters, and those with the
    /// hyphen and the wild card.
    const USUAL: &[usize] = &[0, 0x21, 0xF0];

    /// The same characters stand for each of these character sets.
    fn font(family: u16, sets: &[usize], set: &[u16]) -> Vec<u8> {
        let mut words = vec![0; 14];
        words[3] = 1;
        words[12] = 14;
        // The font: its character sets, then its description.
        const SETS: usize = 0xF2;
        let font = words.len();
        words.resize(font + 12 + 2 * SETS, 0);
        words[font + 3] = SETS as u16;
        for set in sets {
            words[font + 12 + 2 * set] = 12 + 2 * SETS as u16 + 5;
        }
        words.push(0);
        words.extend(face(family));
        words.extend(set);
        words[2] = 0xFFFF;
        words[10] = (words.len() - font) as u16;
        words.into_iter().flat_map(u16::to_be_bytes).collect()
    }

    /// A font whose characters are `width` pixels and `mica` micas wide.
    /// Their picture is one row of four pixels less than the width, just
    /// above the baseline; the space's is empty, and `~` is not there.
    pub fn pictures(family: u16, width: u8, mica: u16) -> Vec<u8> {
        with_sets(family, USUAL, width, mica)
    }

    /// A file that holds this font two times.
    pub fn twice(font: &[u8]) -> Vec<u8> {
        let mut file = font[..28].to_vec();
        file[7] = 2;
        file[25] = 16;
        file.extend([0, 16, 0, 0]);
        file.extend(&font[28..]);
        file
    }

    /// The same without the hyphen and the wild card.
    pub fn letters(family: u16, width: u8, mica: u16) -> Vec<u8> {
        with_sets(family, &[0], width, mica)
    }

    pub fn with_sets(family: u16, sets: &[usize], width: u8, mica: u16) -> Vec<u8> {
        let mut set = vec![0, 0, 0x200, 0, 0, 1, 1, 0, 0, 0, 0, 0];
        set.extend((0..256).map(|c| match c {
            0..0x20 => 0,
            0x20 => 2,
            _ => 1,
        }));
        set.extend((0..256).map(|c| if c == 0x7E { 0xFFFF } else { mica }));
        set.extend([u16::from_be_bytes([width; 2]); 128]);
        let row = !(u32::MAX >> (width - 4));
        set.extend([0, (row >> 16) as u16, row as u16]);
        font(family, sets, &set)
    }

    /// A font of `pictures` without a picture of this letter.
    pub fn without(letter: u8, mut font: Vec<u8>) -> Vec<u8> {
        let space = font.windows(6).position(|w| w == [0, 2, 0, 1, 0, 1]).unwrap();
        font[space + 2 * usize::from(letter - b' ') + 1] = 0;
        font
    }

    /// A font that does not say that it has serifs.
    pub fn without_serifs(mut font: Vec<u8>) -> Vec<u8> {
        let stored = face(1).map(u16::to_be_bytes);
        let at = font.windows(8).position(|w| w == stored.as_flattened()).unwrap();
        font[at + 2] &= !0x40;
        font
    }

    /// The font the workstation writes names in, `width` pixels a letter.
    pub fn system(width: u8) -> Vec<u8> {
        of_the_workstation(pictures(1, width, 300))
    }

    /// The font, of family 1, as the one of the workstation's own words.
    pub fn of_the_workstation(mut font: Vec<u8>) -> Vec<u8> {
        let face = face(1).map(u16::to_be_bytes);
        let at = font.windows(8).position(|w| w == face.as_flattened()).unwrap();
        font[at..at + 4].copy_from_slice(&[12, 0x40, 0x40, 0x02]);
        font
    }

    /// A file of icons for these types: a frame of one pixel round the
    /// whole field, and two lines of three letters for the name.
    pub fn icons(types: &[u32]) -> Vec<u8> {
        let mut out = super::super::icon::MARK.to_vec();
        let stored = |t: &u32| t.rotate_right(16).to_be_bytes();
        out.extend(types.iter().flat_map(stored));
        out.resize(1024, 0);
        for t in types {
            let full = [0xFFFF, 0xFFFF, 0xFFFF, 0xFFFF, 0xFF00];
            let sides = [0x8000, 0, 0, 0, 0x0100];
            let mut words: Vec<u16> = vec![10, 20, 30, 26];
            words.extend([0x8008; 13]);
            words.resize(33, 0);
            words.extend((0..72).flat_map(|y| if matches!(y, 0 | 71) { full } else { sides }));
            words.resize(782, 0);
            words.extend(full.repeat(72));
            words.resize(1278, 0);
            out.extend(stored(t));
            out.extend(words.into_iter().flat_map(u16::to_be_bytes));
        }
        out
    }

    /// A lexicon with one word of small letters. `-` in it is a good
    /// place to hyphenate, `=` a bad one.
    pub fn lexicon(word: &str) -> Vec<u8> {
        const LETTERS: u8 = 0x20;
        const FIRST_ARC: u8 = 4;
        let mut words = vec![0_u16; 34];
        let mut bytes = Vec::new();
        let mut table = |words: &mut Vec<u16>, header: usize, content: &[u8]| {
            words[header] = 68 + bytes.len() as u16;
            bytes.extend(content);
            bytes.resize(bytes.len().next_multiple_of(2), 0);
            words[header]
        };
        words[2] = 0x2602;
        words[16] = 1;
        words[27] = 0x203;
        words[32] = 1;
        words[3] = u16::from_be_bytes([0, FIRST_ARC]);
        words[4] = u16::from_be_bytes([FIRST_ARC; 2]);
        words[22] = b'a'.into();
        words[23] = 26 << 8 | 1;
        table(&mut words, 5, &(0..26).map(|i| LETTERS + 4 * i).collect::<Vec<_>>());
        table(&mut words, 31, &[2, 0, 0]);
        let mut arcs: Vec<u8> = word.bytes().map(|b| FIRST_ARC + match b {
            b'-' => 4,
            b'=' => 12,
            letter => LETTERS + 4 * (letter - b'a'),
        }).collect();
        *arcs.last_mut().unwrap() |= 1;
        // The first place in the graph stands for no word at all.
        arcs.insert(0, 0);
        arcs.push(0);
        table(&mut words, 9, &arcs);
        let mut first = [0; 3 * 40];
        first[3 * usize::from((LETTERS >> 2) + word.as_bytes()[0] - b'a') + 2] = 1;
        let first = table(&mut words, 0, &first);
        let marks = table(&mut words, 0, &[5, 12, 4, 8, 12]);
        let part: Vec<u8> = [0, first, 0, 0, 0, 0, 0, marks].iter().flat_map(|w: &u16| w.to_be_bytes()).collect();
        let part = table(&mut words, 0, &part);
        table(&mut words, 21, &part.to_be_bytes());
        // Its length in three bytes.
        let [high, low] = (68 + bytes.len() as u16).to_be_bytes();
        (words[0], words[1]) = (high.into(), u16::from(low) << 8);
        words.into_iter().flat_map(u16::to_be_bytes).chain(bytes).collect()
    }

    /// A hyphenation program of our own for the language of a number: it
    /// divides every word after `at` typed letters.
    pub fn program(language: u8, at: u8) -> Vec<u8> {
        const PAGE: usize = 256;
        // Each begins with the size of its variables.
        let read = [
            0, 0xA4, 0xA5, 0xA5, 0xA5, 0x27, 0x25, // Keeps what reads and what writes the word.
            0x0E, 0xDF, 0xA8, 0xCB, 0x8B, 9, 0x1D, // The next character. After the last, go on below.
            0x10, 0x05, 0xE0, 0x88, 0xF6, // Writes it, and again.
            0, 0xA4, 0xEF,
        ];
        let divide = [
            0, 0xA5, 0x25, 0xA5, // Keeps where the places go.
            0xC1, 0x0E, 0x4C, 0, // There is one.
            0xCE, 0, at, 0x0E, 0x4C, 1, 0xEF,
        ];
        let divides = read.len() as u8;
        let starts = divides + divide.len() as u8;
        let start = [0, 0xCD, language, 0x19, 0xFD, 0, 0, 0x75, 1, 0xFD, 0, divides, 0x75, 3, 0xD2, 0xE1, 0xEF];
        let mut code = [&read[..], &divide, &start].concat();
        let length = code.len() as u16;
        code.resize(2 * PAGE, 0);

        let mut words = vec![0_u16; 0x40];
        words[0] = 6103;
        let mut table = |number: usize, content: &[u16]| {
            (words[16 + 2 * number], words[17 + 2 * number]) = (words.len() as u16, content.len() as u16);
            words.extend(content);
        };
        // Names, each after its length.
        let names = b"\0\0\0\0\x11HyphenationOfOurs\x07XString\x15HyphenationCommonDefs";
        table(0, &names.chunks(2).map(|b| u16::from_be_bytes([b[0], b[1]])).collect::<Vec<_>>());
        table(1, &[1]);
        // The module's code is in the first segment, after the page of tables.
        table(2, &[0, 0, 0, 0, 0, length, 0, 0, 0, 0, 0, 0]);
        table(3, &[19, 0, 0, 2, 27, 0, 0, 3]);
        table(5, &[3, starts.into(), 0, divides.into()]);
        table(6, &[0xFFFE, 2, 1 << 8]);
        // What it calls, the last first.
        table(13, &[3, 3, 0, 2, 28, 2, 10]);
        words.resize(PAGE, 0);
        words.into_iter().flat_map(u16::to_be_bytes).chain(code).collect()
    }

    /// A font with the widths on paper only.
    pub fn widths(family: u16, mica: u16) -> Vec<u8> {
        let mut set = vec![0, 0, 0x2FF, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        set.extend([mica; 256]);
        font(family, USUAL, &set)
    }
}

use made::{program, flowing, flowing_from_a_stop, flowing_with_an_anchor, flowing_to_a_mark, footnote, styled, styled_in, DECIMAL_TAB, RIGHT_TAB, document, lexicon, pictures, table, widths, CENTERED, HYPHENATED, JUSTIFIED, LEFT};

/// The columns where characters begin, for each line of the page.
/// A document as ViewPoint 1 stored it, where it has that form.
pub fn opened(document: &[u8]) -> Document {
    Document::open(document).unwrap().with(&stored_by(1, None))
}

pub mod cards;
pub mod stack;
pub mod star;

/// What the software with this number keeps beside a document.
pub(crate) fn stored_by(software: u16, looks: Option<u16>) -> Beside {
    Beside::read(|number| match number {
        4374 => looks.map(|looks| vec![0, 0, 0, 0, 0, 0, looks]),
        4376 => Some(vec![0x0010, 0xA72E, software]),
        _ => None,
    })
}

fn drawn(document: &[u8], fonts: &[Vec<u8>]) -> Vec<Vec<i32>> {
    drawn_with(document, fonts, None)
}

fn drawn_with(document: &[u8], fonts: &[Vec<u8>], english: Option<Dictionary>) -> Vec<Vec<i32>> {
    let mut resources = Resources { fonts: ScreenFonts::default(), dictionaries: english.into_iter().collect(), ..Resources::default() };
    for font in fonts {
        resources.fonts.add(font).unwrap();
    }
    let picture = opened(document).draw(0, &resources, View::Printed).unwrap();
    let black = |x: i32, y: i32| x >= 0 && picture.pixels[(y * picture.size.width + x) as usize] == [0; 3];
    (0..picture.size.height)
        .map(|y| (0..picture.size.width).filter(|&x| black(x, y) && !black(x - 1, y)).collect::<Vec<_>>())
        .filter(|line| !line.is_empty())
        .collect()
}

/// Ten pixels on the screen, on paper about as wide.
const TEN: u16 = 352;

#[test]
fn a_line_is_broken_at_the_last_space_that_fits() {
    let lines = drawn(&document("|abcd efgh ij", LEFT, 1), &[pictures(1, 10, TEN)]);
    assert_eq!(lines, [vec![10, 20, 30, 40, 60, 70, 80, 90], vec![10, 20]]);
}

#[test]
fn the_width_on_paper_breaks_a_line_and_the_width_on_the_screen_places_it() {
    let lines = drawn(&document("|abc def", LEFT, 1), &[pictures(1, 10, 2 * TEN)]);
    assert_eq!(lines, [vec![10, 20, 30], vec![10, 20, 30]]);
}

#[test]
fn a_justified_line_reaches_the_right_limit_and_the_last_one_does_not() {
    let lines = drawn(&document("|ab cd ef gh ij", JUSTIFIED, 1), &[pictures(1, 10, TEN)]);
    assert_eq!(lines, [vec![10, 20, 50, 60, 90, 100], vec![10, 20, 40, 50]]);
}

#[test]
fn a_centered_line_stands_in_the_middle() {
    let lines = drawn(&document("|abcd", CENTERED, 1), &[pictures(1, 10, TEN)]);
    assert_eq!(lines, [vec![39, 49, 59, 69]]);
}

/// The letters on each line of a word that is too long for one.
fn divided(text: &str, look: u8, word: &str) -> Vec<usize> {
    let english = Dictionary::open(&lexicon(word)).unwrap();
    let hyphens = [pictures(1, 10, TEN)];
    drawn_with(&document(text, look, 1), &hyphens, Some(english)).iter().map(Vec::len).collect()
}

#[test]
fn a_word_is_divided_where_the_lexicon_says_with_a_hyphen() {
    assert_eq!(divided("|abcdef ghijkl", HYPHENATED, "gh-ijkl"), [6 + 3, 4]);
    assert_eq!(divided("|abcdef ghijkl", LEFT, "gh-ijkl"), [6, 6]);
    assert_eq!(divided("|abcdef xyijkl", HYPHENATED, "gh-ijkl"), [6, 6]);
}

/// The same where a program divides every word after `at` typed letters.
fn divided_by_a_program(text: &str, at: u8) -> Vec<usize> {
    let program = Dictionary::open(&program(0, at)).unwrap();
    drawn_with(&document(text, HYPHENATED, 1), &[pictures(1, 10, TEN)], Some(program)).iter().map(Vec::len).collect()
}

#[test]
fn a_word_is_divided_where_the_program_of_its_language_says() {
    assert_eq!(divided_by_a_program("|abcdef ghijkl", 2), [6 + 3, 4]);
    assert_eq!(divided_by_a_program("|abcdef ghijkl", 1), [6, 6]);
}

#[test]
fn a_word_with_a_hyphen_or_an_apostrophe_is_not_divided_after_it() {
    assert_eq!(divided_by_a_program("|ab d-fghijkl", 2), [2 + 2, 7]);
    assert_eq!(divided_by_a_program("|ab e'fghijkl", 2), [2, 9]);
}

#[test]
fn a_word_alone_on_its_line_keeps_one_letter_less_before_its_hyphen() {
    assert_eq!(divided_by_a_program("|ghijklmnopqr", 8), [8 + 1, 4]);
    assert_eq!(divided_by_a_program("|ghijklmnopqr", 9), [10, 2]);
}

#[test]
fn a_letter_with_its_accent_in_it_counts_as_the_two_it_is_typed_as() {
    assert_eq!(xchar::spelled(0xF121), [0xC1, 0x41]);
    assert_eq!(xchar::spelled(0x61), [0x61]);
}

#[test]
fn a_capital_word_is_divided_as_its_small_letters_are() {
    assert_eq!(divided("|abcdef Ghijkl", HYPHENATED, "gh-ijkl"), [6 + 3, 4]);
}

#[test]
fn a_better_place_to_divide_wins_unless_a_later_one_has_letters_to_spare() {
    assert_eq!(divided("|abcd ghijkl", HYPHENATED, "gh-i=jkl"), [4 + 3, 4]);
    assert_eq!(divided("|a ghijklmnop", HYPHENATED, "gh-i=jklmnop"), [1 + 4, 7]);
}

#[test]
fn at_least_two_letters_stay_on_each_side_of_a_hyphen() {
    assert_eq!(divided("|abcdef ghijkl", HYPHENATED, "g-hijkl"), [6, 6]);
    assert_eq!(divided("|abcd ghijkl", HYPHENATED, "ghijk-l"), [4, 6]);
}

#[test]
fn text_after_a_right_tab_ends_at_its_stop() {
    let lines = drawn(&document("|a/bc", LEFT, 1), &[pictures(1, 10, TEN)]);
    assert_eq!(lines, [vec![10, 39, 49]]);
}

#[test]
fn text_too_wide_for_its_tab_begins_where_the_tab_was_reached() {
    let lines = drawn(&document("|ab/cdef", LEFT, 1), &[pictures(1, 10, TEN)]);
    assert_eq!(lines, [vec![10, 20, 29, 39, 49, 59]]);
}

#[test]
fn a_number_without_a_point_ends_at_a_decimal_tab_whatever_comes_after() {
    let lines = drawn(&styled(&[(1, "|/12 : 5")], DECIMAL_TAB, [0; 4]), &[pictures(1, 10, TEN)]);
    assert_eq!(lines, [vec![39, 49, 69, 89]]);
}

#[test]
fn a_line_ends_after_a_hyphen_unless_the_next_character_begins_no_line() {
    let lines = |text| drawn(&document(text, LEFT, 1), &[pictures(1, 10, TEN)]).iter().map(Vec::len).collect::<Vec<_>>();
    assert_eq!(lines("|ab cde-fghi"), [6, 4]);
    assert_eq!(lines("|ab cde-)ghi"), [2, 8]);
}

#[test]
fn a_row_of_hyphens_longer_than_its_line_has_one_on_each_after_the_first() {
    let lines = |before: &str, hyphens| drawn(&document(&[before, &"-".repeat(hyphens)].concat(), LEFT, 1), &[pictures(1, 10, TEN)]).iter().map(Vec::len).collect::<Vec<_>>();
    assert_eq!(lines("|", 22), [10, 1, 1, 10]);
    assert_eq!(lines("|ab ", 11), [2, 1, 10]);
}

#[test]
fn text_after_a_decimal_tab_has_its_point_at_the_stop() {
    let lines = drawn(&styled(&[(1, "|/12.5")], DECIMAL_TAB, [0; 4]), &[pictures(1, 10, TEN)]);
    assert_eq!(lines, [vec![39, 49, 59, 69]]);
}

/// The rows with black, and their first and last black pixel.
fn inked(document: &[u8]) -> Vec<(i32, i32, i32)> {
    let mut resources = Resources::default();
    resources.fonts.add(&pictures(1, 10, TEN)).unwrap();
    let picture = opened(document).draw(0, &resources, View::Printed).unwrap();
    let rows = picture.pixels.chunks(picture.size.width as usize).zip(0..);
    rows.filter_map(|(row, y)| {
        let black = |p: &[u8; 3]| *p == [0; 3];
        Some((y, row.iter().position(black)? as i32, row.iter().rposition(black)? as i32))
    }).collect()
}

#[test]
fn raised_and_lowered_text_keeps_its_letters_and_changes_its_row() {
    const SUPER: u16 = 4;
    let [plain, raised] = [1, 2].map(|style| inked(&styled(&[(style, "|ab")], RIGHT_TAB, [SUPER, 0, 0, 0])));
    assert_eq!(raised, plain.iter().map(|&(y, a, b)| (y - 2, a, b)).collect::<Vec<_>>());
}

#[test]
fn an_accent_stands_over_its_letter_and_takes_no_room() {
    let lines = drawn(&styled(&[(1, "|a^b")], RIGHT_TAB, [0; 4]), &[pictures(1, 10, TEN)]);
    assert_eq!(lines, [vec![10, 20]]);
}

#[test]
fn an_accent_and_its_letter_are_one_character_where_there_is_one() {
    assert_eq!([(0xC2, b'e'), (0xC1, b'A'), (0xCF, b'Z'), (0xC7, b'I')].map(|(a, l)| xchar::accented(a, l.into())), [Some(0xF1B1), Some(0xF121), Some(0xF170), Some(0xF143)]);
    assert_eq!([(0xC4, b'e'), (0xC7, b'i'), (0x41, b'e')].map(|(a, l)| xchar::accented(a, l.into())), [None; 3]);
}

#[test]
fn the_number_of_a_footnote_is_shown_and_its_paragraph_goes_on_in_the_next_block() {
    // The first block's line is spread to the right limit: it is not the
    // paragraph's last.
    let lines = drawn(&footnote(), &[pictures(1, 10, TEN)]);
    assert_eq!(lines, [vec![10, 20, 30, 40, 50, 100], vec![10, 20]]);
}

#[test]
fn a_letter_wider_than_its_block_goes_on_in_the_row_below() {
    let rows = |width| drawn(&made::narrow("|a"), &[pictures(1, width, TEN)]);
    // The picture is 4 pixels less than the letter, and the block's strip
    // has 16.
    assert_eq!(rows(20), [vec![10]]);
    assert_eq!(rows(24), [vec![10], vec![10]]);
}

#[test]
fn an_end_of_a_curve_as_narrow_as_one_column_is_not_filled() {
    let mut picture = Picture::new(Size { width: 24, height: 24 });
    let mut tracer = trace::Tracer { picture: &mut picture, origin: Point { x: 2, y: 2 }, color: &|_| [0; 3], form: text::Form::Words, edition: Edition::Later };
    let [from, control, to] = [(0, 16), (11, 3), (3, 0)].map(|(x, y)| Point { x, y });
    let line = shape::Line { width: 1, pattern: stroke::Pattern::Solid, color: 1 };
    tracer.draw(&shape::Shape::Curve { from, control, to, sharpness: 9477, line, ends: [shape::End::Square; 2] });
    let row = |y: usize| picture.pixels[y * 24..][..24].iter().enumerate().filter(|(_, p)| **p == [0; 3]).map(|(x, _)| x).collect::<Vec<_>>();
    assert_eq!([row(2), row(3)], [vec![], vec![5]]);
}

#[test]
fn a_block_keeps_the_indent_of_the_one_before_only_if_it_says_so() {
    let first = |kept, next| drawn(&flowing_from_a_stop("|a>bc", kept, next), &[pictures(1, 10, TEN)]).pop().unwrap()[0];
    assert_eq!(first(true, "de"), 59);
    assert_eq!(first(false, "de"), 10);
}

#[test]
fn an_older_equation_is_shown_found_and_printed() {
    let mut resources = Resources::default();
    resources.fonts.add(&made::pictures(0, 10, 352)).unwrap();
    let document = Document::open(&made::older_equation()).unwrap();
    let lines = document.text(0, &resources).unwrap();
    let line = lines.iter().find(|line| line.text == "xy").unwrap();
    let picture = document.draw(0, &resources, View::Printed).unwrap();
    let (x, y) = (line.at.0 as usize, line.at.1 as usize);
    assert_eq!(picture.pixels[(y - 1) * picture.size.width as usize + x], [0; 3]);
    let master = document.interpress(&resources, Printing { name: b"a", sender: b"b", colors: Colors::Black }).unwrap();
    for letter in *b"Sxy" {
        assert!(master.windows(3).any(|part| part == [0xC1, 1, letter]), "{}", char::from(letter));
    }
}

#[test]
fn the_number_of_an_older_footnote_is_shown() {
    let fonts = [pictures(1, 10, TEN)];
    assert_eq!(drawn(&made::older_footnote("|ab"), &fonts), drawn(&made::older("|abxy"), &fonts));
}

#[test]
fn a_new_line_at_the_beginning_of_a_block_ends_the_last_line_of_the_one_before() {
    let lines = drawn(&flowing("|ab cd", 1, ";ef"), &[pictures(1, 10, TEN)]);
    assert_eq!(lines, [vec![10, 20, 40, 50], vec![10, 20]]);
}

#[test]
fn a_new_line_at_the_beginning_of_a_block_leaves_no_line_unless_its_paragraph_ends_there() {
    let block = |content, next| inked(&flowing(content, 2, next)).into_iter().next_back().map(|(y, ..)| y);
    let plain = block("|ab", "cd");
    assert_eq!(block("|ab;", ";cd"), plain);
    // The block below has room for one line, which the empty one takes.
    assert_eq!(block("|ab", ";|cd"), block("|ab", ""));
    assert_ne!(block("|ab", ""), plain);
}

#[test]
fn every_new_line_at_the_end_of_a_paragraph_leaves_an_empty_line() {
    let last = |content| inked(&document(content, LEFT, 1)).into_iter().next_back().map(|(y, ..)| y).unwrap();
    let [one, two, three] = ["|ab;|cd", "|ab;;|cd", "|ab;;;|cd"].map(last);
    assert!(one < two);
    assert_eq!(two - one, three - two);
}

#[test]
fn a_new_line_after_the_spaces_that_end_a_full_line_goes_with_it() {
    let last = |content| inked(&document(content, CENTERED, 1)).into_iter().next_back().map(|(y, ..)| y).unwrap();
    assert_eq!(last("|abcdefghij  ;kl"), last("|abcdefghij  kl"));
}

#[test]
fn a_paragraph_tab_has_the_further_lines_begin_at_its_stop() {
    let lines = drawn(&document("|a>bcd efg hij", LEFT, 1), &[pictures(1, 10, TEN)]);
    // Its stop is a right one, so the text before it ends there.
    assert_eq!(lines, [vec![10, 19, 29, 39, 59, 69, 79], vec![59, 69, 79]]);
}

#[test]
fn a_tab_in_a_centered_line_is_as_wide_as_its_mark() {
    let lines = drawn(&document("|a/b", CENTERED, 1), &[pictures(1, 10, TEN)]);
    assert_eq!(lines[0][1] - lines[0][0], 19);
}

#[test]
fn only_two_spaces_at_the_end_of_a_full_line_are_passed_over() {
    let line = |content| drawn(&document(content, CENTERED, 1), &[pictures(1, 10, TEN)]).remove(0);
    let spaces = " ".repeat(12);
    // Ten places fit; of its eight spaces six stay and move the text.
    assert_eq!(line(&format!("|ab{spaces}")), line("|ab      "));
}

#[test]
fn text_is_cut_off_where_its_block_ends() {
    // The row above the baseline, 9 points down, has all there is to see.
    let lines = |height| drawn(&made::high(height, "|ab", LEFT, 1), &[pictures(1, 10, TEN)]).len();
    assert_eq!([lines(8), lines(9)], [0, 1]);
}

#[test]
fn columns_stand_below_a_frame_across_all_of_them() {
    let rows = |file: &[u8]| inked(file).into_iter().map(|(y, first, _)| (y, first)).collect::<Vec<_>>();
    let alone: Vec<_> = rows(&document("|ab", LEFT, 1)).into_iter().map(|(y, x)| (y + 20, x)).collect();
    assert_eq!(rows(&made::below_a_frame("|ab")), alone);
}

#[test]
fn a_word_divided_between_two_blocks_gets_its_hyphen() {
    let lines = drawn(&flowing("|ab cd", 1, "ef"), &[pictures(1, 10, TEN)]);
    assert_eq!(lines[0], [10, 20, 80, 90, 100]);
}

#[test]
fn the_last_line_of_a_block_is_spread_when_only_an_anchor_is_left_for_the_next() {
    let first = |document: &[u8]| drawn(document, &[pictures(1, 10, TEN)]).remove(0);
    assert_eq!(first(&flowing_with_an_anchor("|ab cd ", 1, "|ef")), [10, 20, 40, 50]);
    assert_eq!(first(&flowing_with_an_anchor("|ab cd ", 2, "|ef")), [10, 20, 90, 100]);
    assert_eq!(first(&flowing("|ab cd ", 2, "|ef")), [10, 20, 40, 50]);
    assert_eq!(first(&flowing_with_an_anchor("|ab cd;", 2, "|ef")), [10, 20, 40, 50]);
}

#[test]
fn a_centered_text_too_long_for_its_line_is_still_measured_whole() {
    const CENTER_TAB: u8 = 1;
    let line = |content| drawn(&styled_in(70, &[(1, content)], CENTER_TAB, [0; 4]), &[pictures(1, 6, 200)]).remove(0);
    assert_eq!(line("|/ab"), [53, 59]);
    assert_eq!(line("|/ab cdefg"), [35, 41]);
    assert_eq!(line("|/ab;cdefg"), [53, 59]);
}

#[test]
fn a_character_set_is_chosen_even_when_the_choice_is_cut_between_two_runs() {
    let mut run = xchar::Run::OneSet(0);
    let codes = ["a\u{FF}", "\u{21}b", "\u{FF}\u{FF}", "\0\u{22}", "c"].map(|piece| {
        let mut chars = piece.chars();
        std::iter::from_fn(|| xchar::next(&mut chars, &mut run)).collect::<Vec<_>>()
    });
    assert_eq!(codes, [vec![0x61], vec![0x2162], vec![], vec![], vec![0x2263]]);
}

#[test]
fn a_highlight_reaches_a_pixel_past_both_ends_of_its_text() {
    let lines = drawn(&styled(&[(1, "|a"), (2, "b")], RIGHT_TAB, [0, 0, 0, 0x8001]), &[pictures(1, 10, TEN)]);
    assert_eq!(lines.iter().map(|l| l.last().copied()).collect::<Vec<_>>(), vec![Some(19); 12]);
}

#[test]
fn a_color_is_shown_as_the_nearest_the_screen_has() {
    assert_eq!([[10_000, 0, 0], [0, 0, 0], [5_000, 0, 0], [1_200, 0, 0]].map(palette::shown), [[255; 3], [0; 3], [186; 3], [90; 3]]);
}

#[test]
fn only_a_heading_shows_the_page_number() {
    let fonts = [pictures(1, 10, TEN)];
    assert_eq!(drawn(&made::heading("|a#b"), &fonts), [vec![0, 10, 20]]);
    assert_eq!(drawn(&document("|a#b", LEFT, 1), &fonts), [vec![10, 20]]);
}

#[test]
fn a_document_of_globalview_for_x_reads_as_one_of_windows() {
    let fonts = [pictures(1, 10, TEN)];
    let windows = made::document("|ab c#|d/e fghijklm", made::LEFT, 1);
    assert_eq!(drawn(&made::in_bytes(&windows), &fonts), drawn(&windows, &fonts));
}

#[test]
fn a_document_of_viewpoint_2_reads_as_a_later_one() {
    let fonts = [pictures(1, 10, TEN)];
    let content = "|ab c#|d/e fghijklm";
    assert_eq!(drawn(&made::older(content), &fonts), drawn(&made::document(content, made::LEFT, 1), &fonts));
}

#[test]
fn a_cell_in_a_row_within_a_row_is_shown_where_the_row_is() {
    let mut resources = Resources::default();
    resources.fonts.add(&pictures(1, 10, TEN)).unwrap();
    let pixels = |file: &[u8]| Document::open(file).unwrap().draw(0, &resources, View::Printed).unwrap().pixels;
    assert!(pixels(&made::row_in_row("|ab")) == pixels(&table("|ab", false, 0)));
}

#[test]
fn a_row_of_an_older_table_is_as_high_as_it_was_stored() {
    let high = |content| inked(&made::older_table(content)).len();
    assert_eq!(high("|ab;cd"), high("|ab"));
}

#[test]
fn what_follows_an_older_block_stands_where_its_text_ends_now() {
    let frame = |content| inked(&made::older_above_a_frame(content)).into_iter().find(|row| row.2 == 89).unwrap().0;
    assert_eq!([frame("|ab"), frame("|ab;cd")], [22, 34]);
}

#[test]
fn a_character_set_that_a_font_lacks_is_shown_from_classic() {
    const CLASSIC: u16 = 0;
    let first = |fonts: &[Vec<u8>]| drawn(&document("|a-b", LEFT, 1), fonts).remove(0);
    let letters = made::letters(1, 10, TEN);
    // Classic's hyphen is wider than the letters.
    assert_eq!(first(&[letters, pictures(CLASSIC, 14, TEN)]), [10, 20, 34]);
}

#[test]
fn the_wild_card_has_the_same_picture_in_every_font() {
    let mut fonts = ScreenFonts::default();
    for (family, width) in [(1, 10), (2, 20)] {
        fonts.add(&pictures(family, width, TEN)).unwrap();
    }
    for family in [1, 2] {
        let card = fonts.glyph(Face::read(&made::face(family)).unwrap(), 0xF0E5).unwrap();
        let row = |y| card.columns().map(|x| if card.black(x, y) { '#' } else { '.' }).collect::<String>();
        assert_eq!([row(0), row(5)], [".###########....", ".#...###...#...."]);
    }
}

#[test]
fn a_font_of_widths_only_borrows_the_widest_pictures_that_are_no_wider() {
    let paper = widths(1, 340);
    let fonts = [pictures(2, 6, 200), paper.clone(), pictures(3, 8, 330), pictures(4, 12, 400)];
    let lines = drawn(&document("|ab", LEFT, 1), &fonts);
    assert_eq!(lines, [vec![10, 18]]);
    let narrower_only = [paper, pictures(5, 14, 500), pictures(4, 12, 400)];
    assert_eq!(drawn(&document("|ab", LEFT, 1), &narrower_only), [vec![10, 22]]);
}

#[test]
fn an_older_block_as_wide_as_its_text_is_measured_again() {
    // On paper the ten characters are a little less than 99 points wide.
    let fonts = [pictures(1, 10, 349)];
    let content = "|abcd efghi";
    let [fitted, stored] = [made::older_fitted(content, false), made::older(content)].map(|d| drawn(&d, &fonts));
    assert_eq!(stored, [vec![10, 20, 30, 40, 60, 70, 80, 90, 100]]);
    assert_eq!(fitted, [vec![10, 20, 30, 40, 59, 69, 79, 89, 99]]);
}

#[test]
fn an_older_frame_is_as_large_as_the_text_it_fits() {
    let size = |content| {
        let rows = inked(&made::older_fitted(content, true));
        let (top, left, right) = rows[0];
        (right - left + 1, rows.last().unwrap().0 - top + 1)
    };
    // Four points of space on each side, and lines of 12 points.
    assert_eq!(size("|ab"), (28, 20));
    assert_eq!(size("|abcd|e"), (48, 32));
}

#[test]
fn viewpoint_2_keeps_the_sizes_it_stored_itself() {
    let high = |version| {
        let document = Document::open(&made::older_fitted("|ab|cd", true)).unwrap().with(&stored_by(version, None));
        let picture = document.draw(0, &Resources::default(), View::Printed).unwrap();
        picture.pixels.chunks(picture.size.width as usize).filter(|row| row.contains(&[0; 3])).count()
    };
    assert_eq!([high(1), high(2)], [32, 60]);
}

#[test]
fn an_older_frame_is_a_point_wider_where_a_text_at_the_right_would_fill_it() {
    let wide = |document: &[u8]| inked(document)[0].2 - inked(document)[0].1 + 1;
    // A letter is as wide as ten points to the mica.
    assert_eq!([made::older_fitted("|a", true), made::older_at_the_right("|a")].map(|d| wide(&d)), [18, 19]);
}

#[test]
fn an_older_frame_whose_text_has_no_width_stays_as_large_as_it_was() {
    let high = |document: &[u8]| shape(document).last().unwrap().0 - shape(document)[0].0;
    assert_eq!([high(&made::older_without_width("|ab|cd")), high(&made::older_fitted("|ab|cd", true))], [60, 32]);
}

#[test]
fn dots_lead_to_a_stop_that_has_them() {
    const DOTTED: u8 = 4;
    let lines = |tab| drawn(&styled(&[(1, "|/c")], tab, [0; 4]), &[pictures(1, 6, 200)]);
    assert_eq!(lines(RIGHT_TAB), [[53]]);
    // One in each cell of 6 points but the two next to the text.
    assert_eq!(lines(RIGHT_TAB | DOTTED), [[22, 28, 34, 40, 53]]);
    // A decimal one has none, whatever it says.
    assert_eq!(lines(DECIMAL_TAB | DOTTED), lines(DECIMAL_TAB));
}

#[test]
fn pictures_of_a_font_come_before_its_widths_in_either_order() {
    let [paper, own] = [widths(1, TEN), pictures(1, 10, TEN)];
    let other = pictures(2, 8, TEN);
    for fonts in [[other.clone(), paper.clone(), own.clone()], [own, other, paper]] {
        assert_eq!(drawn(&document("|ab", LEFT, 1), &fonts), [vec![10, 20]]);
    }
}

#[test]
fn of_two_fonts_of_one_look_the_one_in_a_file_with_others_comes_first() {
    let [windows, other] = [pictures(1, 9, TEN), pictures(1, 10, TEN)];
    for fonts in [[windows.clone(), made::twice(&other)], [made::twice(&other), windows]] {
        assert_eq!(drawn(&document("|ab", LEFT, 1), &fonts), [vec![10, 20]]);
    }
}

#[test]
fn a_character_no_font_has_is_a_black_box() {
    let lines = drawn(&document("|a~", LEFT, 1), &[pictures(1, 10, TEN)]);
    assert!(lines.len() > 1, "{lines:?}");
    assert!(lines.iter().all(|line| line.contains(&21)), "{lines:?}");
}

#[test]
fn text_that_runs_down_stands_in_lines_from_the_right() {
    assert_eq!(inked(&made::down("|ab|c", LEFT)), [(10, 87, 104), (11, 99, 104)]);
}

#[test]
fn a_document_that_is_cut_off_or_leads_in_a_ring_is_refused() {
    let whole = document("|ab", LEFT, 1);
    assert_eq!(Document::open(&whole[..100]).err(), Some(DocumentError::NotADocument));
    assert_eq!(Document::open(&whole[..600]).err(), Some(DocumentError::Damaged("a segment is cut off")));
    let mut ring = whole;
    // The column's child becomes the column itself.
    let column = PAGE + 2 * (10 + 17);
    let own = (27_u16 << 3).to_be_bytes();
    ring[column + 2 * 8..column + 2 * 9].copy_from_slice(&own);
    let drawn = Document::open(&ring).unwrap().draw(0, &Resources::default(), View::Printed);
    assert_eq!(drawn.err(), Some(DocumentError::Damaged("the page tree")));
}

#[test]
fn a_page_that_is_not_there_is_refused() {
    let document = Document::open(&document("|ab", LEFT, 1)).unwrap();
    assert_eq!(document.pages(), 1);
    assert_eq!(document.page_size(1).err(), Some(DocumentError::NoSuchPage));
}

/// The black areas of a page without text: where each row of pixels
/// changes, for the rows that differ from the one above.
fn shape(document: &[u8]) -> Vec<(i32, Vec<i32>)> {
    let picture = opened(document).draw(0, &Resources::default(), View::Printed).unwrap();
    let black = |x: i32, y: i32| x >= 0 && x < picture.size.width && picture.pixels[(y * picture.size.width + x) as usize] == [0; 3];
    let mut rows: Vec<(i32, Vec<i32>)> = Vec::new();
    for y in 0..picture.size.height {
        let row: Vec<i32> = (0..=picture.size.width).filter(|&x| black(x, y) != black(x - 1, y)).collect();
        if rows.last().map_or(!row.is_empty(), |last| last.1 != row) {
            rows.push((y, row));
        }
    }
    rows
}

#[test]
fn a_table_has_its_border_inside_and_its_lines_between_columns_and_rows() {
    let thin = 0;
    let between = vec![15, 17, 45, 46, 93, 95];
    assert_eq!(shape(&table("", false, thin)), [
        (10, vec![15, 95]), (12, between.clone()),
        (20, vec![15, 95]), (21, between.clone()),
        (40, vec![15, 95]), (41, between),
        (58, vec![15, 95]), (60, vec![]),
    ]);
}

#[test]
fn an_older_table_draws_its_own_border_as_far_as_its_frame_reaches() {
    let sides = vec![15, 16, 94, 95];
    assert_eq!(shape(&made::bordered(0x2490)), [
        (10, vec![15, 95]), (11, sides.clone()), (20, vec![15, 95]), (21, sides), (59, vec![15, 95]), (60, vec![]),
    ]);
}

#[test]
fn an_older_table_with_a_dotted_border_draws_a_line_inside_it() {
    assert_eq!(shape(&made::bordered(0x6DB0)), [
        (10, vec![15, 94]), (12, vec![15, 17, 92, 94]), (20, vec![15, 94]), (21, vec![15, 17, 92, 94]), (57, vec![15, 94]), (59, vec![]),
    ]);
}

#[test]
fn the_last_corner_of_a_table_within_a_dotted_border_is_there() {
    let rows = shape(&made::bordered_within_dots(0x6DB0));
    let ends = |y| rows.iter().find(|row| row.0 == y).unwrap().1.iter().rev().take(2).copied().collect::<Vec<_>>();
    // The line inside reaches the dots, and the dots below end with two.
    assert_eq!([ends(58), ends(59)], [[95, 16], [95, 93]]);
}

#[test]
fn a_double_border_has_its_outer_corners() {
    let border = Stroke { width: 2, pattern: Pattern::Double, color: 0 }.around(Area { x: 10, y: 10, width: 30, height: 20 }, text::Form::Short);
    let covered = |x, y| border.iter().any(|a| (a.x..a.x + a.width).contains(&x) && (a.y..a.y + a.height).contains(&y));
    // From outside: line, gap, line. The gap ends where the lines cross.
    for (x, y) in [(7, 7), (42, 7), (7, 32), (42, 32)] {
        assert!(covered(x, y), "{x} {y}");
    }
    assert!(!covered(9, 9) && !covered(6, 7) && !covered(43, 32));
}

#[test]
fn the_dashes_of_a_border_are_counted_clockwise_from_its_upper_left_corner() {
    let border = Stroke { width: 2, pattern: Pattern::Dashed, color: 0 }.around(Area { x: 0, y: 0, width: 39, height: 39 }, text::Form::Short);
    let across = |y| border.iter().filter(|a| a.y == y && a.width > 2).map(|a| (a.x, a.x + a.width)).collect::<Vec<_>>();
    let [mut upper, mut lower] = [-1, 38].map(across);
    upper.sort_unstable();
    lower.sort_unstable();
    // The first dash is a pixel shorter than the last.
    assert_eq!(upper, [(-1, 11), (15, 23), (27, 40)]);
    assert_eq!(lower, [(-1, 12), (16, 24), (28, 40)]);
}

#[test]
fn a_table_wider_than_its_frame_loses_its_right_side() {
    // The line between the columns stays 30 points from the left.
    let lines = |document: &[u8]| shape(document)[1].1.clone();
    assert_eq!(lines(&table("", false, 0)), [15, 17, 45, 46, 93, 95]);
    assert_eq!(lines(&made::cut_table()), [15, 17, 45, 46, 83, 85]);
}

#[test]
fn a_frame_wider_than_its_column_is_cut_off_at_the_margins() {
    assert_eq!(shape(&made::wide_frame()), [(10, vec![20, 90]), (12, vec![]), (28, vec![20, 90]), (30, vec![])]);
}

#[test]
fn marks_left_over_from_the_block_before_have_a_line_of_their_own() {
    // The block below has room for one line, which theirs takes.
    assert_eq!(inked(&flowing_to_a_mark("|ab", 1, "|cd")), inked(&flowing("|ab", 1, "")));
    assert_eq!(inked(&flowing_to_a_mark("|ab", 1, "cd")), inked(&flowing("|ab", 1, "cd")));
}

#[test]
fn a_picture_stands_in_its_frame_as_large_as_the_frame_says() {
    const PERCENT: u16 = 1 << 2;
    let [own, right, whole, stretched] = [0, (2 << 14) | (2 << 12) | (200 * PERCENT), 1 << 12, 1 << 14].map(|looks| shape(&made::picture(looks)));
    assert_eq!(own, [(10, vec![10, 11, 13, 14]), (11, vec![11, 13]), (12, vec![])]);
    assert_eq!(right, [(18, vec![22, 24, 28, 30]), (20, vec![24, 28]), (22, vec![])]);
    assert_eq!(whole, [(11, vec![10, 15, 25, 30]), (16, vec![15, 25]), (21, vec![])]);
    assert_eq!(stretched, [(10, vec![10, 15, 25, 30]), (16, vec![15, 25]), (22, vec![])]);
}

#[test]
fn a_picture_of_xws_reads_as_a_later_one() {
    assert_eq!(shape(&made::older_picture(1 << 12)), shape(&made::picture(1 << 12)));
}

#[test]
fn a_picture_with_the_high_half_of_its_numbers_first_reads_the_same() {
    assert_eq!(shape(&made::high_first_picture(1 << 12)), shape(&made::picture(1 << 12)));
    assert_eq!(shape(&made::older_high_first_picture(1 << 12)), shape(&made::picture(1 << 12)));
}

#[test]
fn a_part_of_a_table_without_a_line_has_none_after_it() {
    let sides = vec![15, 17, 93, 95];
    assert_eq!(shape(&table("", false, made::NONE)), [
        (10, vec![15, 95]), (12, sides.clone()), (20, vec![15, 95]), (21, sides), (58, vec![15, 95]), (60, vec![]),
    ]);
}

#[test]
fn a_divided_column_has_a_line_under_its_heading_and_between_its_parts() {
    let rows = shape(&table("", true, 0));
    assert_eq!(rows[2..5], [
        (15, vec![15, 17, 45, 95]),
        (16, vec![15, 17, 45, 46, 65, 66, 93, 95]),
        (20, vec![15, 95]),
    ]);
}

#[test]
fn room_above_and_below_the_parts_of_a_column_raises_their_line() {
    let parts = |document: &[u8]| shape(document).into_iter().find(|(_, x)| x.contains(&65)).unwrap().0;
    assert_eq!(parts(&table("", true, 0)) - parts(&made::table_with_low_parts(2, 1)), 3);
}

#[test]
fn the_columns_stand_below_the_room_of_a_heading_that_is_not_shown() {
    let inside = |room: i32| shape(&made::table_below_a_heading(room as u16)).into_iter().filter(|row| row.0 > 14 + room).map(|(y, xs)| (y - room, xs)).collect::<Vec<_>>();
    let plain = inside(0);
    assert_eq!(inside(4)[..5], plain[..5]);
}

#[test]
fn a_cell_shows_its_text_in_its_row_and_column() {
    let mut resources = Resources::default();
    resources.fonts.add(&pictures(1, 10, TEN)).unwrap();
    let picture = Document::open(&table("|ab", false, 0)).unwrap().draw(0, &resources, View::Printed).unwrap();
    let row = |y: i32| (0..120).filter(|x| picture.pixels[(y * 120 + x) as usize] == [0; 3]).collect::<Vec<_>>();
    // Its one line's baseline is 9 points down, and the font's row just above.
    assert_eq!(row(47), [15, 16, 45, 93, 94]);
    assert_eq!(row(48), [15, 16, 17, 18, 19, 20, 25, 26, 27, 28, 29, 30, 45, 93, 94]);
}

#[test]
fn a_drawn_shape_has_the_pixels_the_workstation_gives_it() {
    for (name, class, record, rows) in made::real_shapes() {
        let picture = Document::open(&made::drawing(&[(class, record.clone())])).unwrap().draw(0, &Resources::default(), View::Printed).unwrap();
        // The frame is 10 points from the page's left and 11 from its top.
        let [left, top, width] = [i32::from(record[0]) + 2, i32::from(record[1]) + 3, i32::from(record[2]) + 16];
        for (y, row) in rows.iter().enumerate() {
            let ours: String = (0..width).map(|x| if picture.pixels[((top + y as i32) * picture.size.width + left + x) as usize] == [0; 3] { '#' } else { '.' }).collect();
            assert_eq!(ours.trim_end_matches('.'), row.trim_end_matches('.'), "{name}, row {y}");
        }
    }
}

/// A folder for one test, gone when it ends.
struct Folder(std::path::PathBuf);

impl Folder {
    fn new(test: &str) -> Folder {
        let folder = std::env::temp_dir().join(format!("xerox-documents-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        Folder(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn names(store: &Store) -> Vec<String> {
    store.list().into_iter().map(|i| i.name).collect()
}

/// Microsoft's COMPRESS with every byte as it is.
fn compressed(bytes: &[u8]) -> Vec<u8> {
    let mut out = b"SZDD\x88\xF0'3A\0".to_vec();
    out.extend((bytes.len() as u32).to_le_bytes());
    for group in bytes.chunks(8) {
        out.push(0xFF);
        out.extend(group);
    }
    out
}

#[test]
fn the_store_finds_fonts_and_dictionaries_anywhere_in_a_file_and_keeps_them() {
    let folder = Folder::new("finds");
    let store = Store::open(&folder.0).unwrap();
    let disc = [&b"odd"[..], &pictures(1, 10, TEN), b"between", &widths(208, 300), &compressed(&lexicon("fg-hi")), &program(3, 2), b"end"].concat();
    assert_eq!(store.install(&disc).unwrap(), Added { fonts: 2, dictionaries: 2, ..Added::default() });
    let expected = ["CG Times Widths", "German Dictionary", "Modern 10", "US English Dictionary"];
    assert_eq!(names(&store), expected);
    assert_eq!(names(&Store::open(&folder.0).unwrap()), expected);
    assert_eq!(store.list()[2].content, Content::Fonts(Fonts {
        families: vec!["Modern".into()],
        sizes: vec![10],
        styles: vec![FontStyle::Regular],
        script: Script::Latin,
        pictures: Pictures::Own,
    }));
    assert_eq!(std::fs::read(folder.0.join("Modern 10")).unwrap(), pictures(1, 10, TEN));
}

#[test]
fn the_fonts_a_family_has_for_another_script_say_so() {
    let folder = Folder::new("scripts");
    let store = Store::open(&folder.0).unwrap();
    let sets: [&[usize]; 6] = [&[0, 0x21, 0x26, 0xF0], &[0x24, 0x25, 0x74, 0x76], &[0x30, 0x7E], &[0xA1, 0xD4], &[0xE0], &[0xE1]];
    store.install(&sets.map(|sets| made::with_sets(1, sets, 10, TEN)).concat()).unwrap();
    let scripts: Vec<_> = store.list().into_iter().filter_map(|i| if let Content::Fonts(f) = i.content { Some((i.name, f.script)) } else { None }).collect();
    let expected = [("Modern 10", Script::Latin), ("Modern Arabic 10", Script::Arabic), ("Modern Chinese 10", Script::Chinese), ("Modern Hebrew 10", Script::Hebrew), ("Modern Kana 10", Script::Kana), ("Modern Kanji 10", Script::Kanji)];
    assert_eq!(scripts, expected.map(|(name, script)| (name.to_string(), script)));
}

#[test]
fn icons_are_found_on_a_disc_and_drawn_with_the_name_in_lines() {
    let folder = Folder::new("icons");
    let store = Store::open(&folder.0).unwrap();
    let disc = [&b"odd"[..], &made::system(10), &compressed(&made::icons(&[4353, 0x25_2A67])), b"end"].concat();
    assert_eq!(store.install(&disc).unwrap(), Added { fonts: 1, icons: 1, ..Added::default() });
    assert_eq!(names(&store), ["Icons", "Modern 12"]);
    assert_eq!(store.list()[0].content, Content::Icons(2));
    assert_eq!(store.install(&made::icons(&[4353])).unwrap(), Added { known: 1, ..Added::default() });

    let resources = store.resources();
    assert_eq!(resources.icons.small(4353).unwrap(), [0x8008; 13]);
    let name: Vec<u16> = "ab cdefgh".bytes().map(u16::from).collect();
    let dots = resources.icon(0x25_2A67, &name).unwrap();
    let ink = |y: usize| (1..71).filter(|x| dots[y * 72 + x] == Dot::Ink).collect::<Vec<_>>();
    // A line is 13 pixels below the last. A word that does not fit goes
    // to the next line, and one that fits on none is cut.
    let letters = |n: usize| (0..n).flat_map(|n| (0..6).map(move |x| 10 + 10 * n + x)).collect::<Vec<_>>();
    assert_eq!((ink(29), ink(42), ink(55)), (letters(2), letters(3), vec![]));
    assert_eq!((dots[0], dots[73]), (Dot::Ink, Dot::Paper));
}

#[test]
fn an_accent_in_an_icons_name_is_one_character_with_its_letter() {
    // Code 0xF1B1 is the small e with an acute accent.
    assert_eq!(crate::xchar::accented(0xC2, 0x65), Some(0xF1B1));
    assert_eq!(super::icon::composed(&[0x63, 0xC2, 0x65, 0xC2, 0x31]), [0x63, 0xF1B1, 0xC2, 0x31]);
}

#[test]
fn a_type_without_an_icon_is_a_box_with_its_number() {
    let mut resources = Resources::default();
    resources.fonts.add(&made::system(8)).unwrap();
    assert_eq!(resources.icon(77, &[]), None, "no icons are installed");
    resources.icons.add(&made::icons(&[4353])).unwrap();
    let dots = resources.icon(77, &[0x61]).unwrap();
    let row = |y: usize| (0..72).map(|x| match dots[y * 72 + x] { Dot::Clear => ' ', Dot::Paper => '.', Dot::Ink => '#' }).collect::<String>();
    assert_eq!(row(4), format!("    {}       ", "#".repeat(61)));
    assert_eq!(row(18).trim(), format!("##...{}{}##", "####....####", ".".repeat(46)));
    assert_eq!(row(21).trim(), "#".repeat(65));
    assert_eq!(row(34).trim(), format!("##...####{}##", ".".repeat(54)));
    assert!(resources.icons.small(77).is_some());
}

#[test]
fn a_font_installed_twice_is_kept_once_and_can_be_removed() {
    let folder = Folder::new("twice");
    let store = Store::open(&folder.0).unwrap();
    let font = pictures(1, 10, TEN);
    store.install(&font).unwrap();
    assert_eq!(store.install(&[font.clone(), font].concat()).unwrap(), Added { known: 2, ..Added::default() });
    assert_eq!(names(&store), ["Modern 10"]);
    store.remove("Modern 10").unwrap();
    assert!(names(&store).is_empty());
    assert!(matches!(store.remove("../Modern 10"), Err(StoreError::NoSuchFile)));
}

#[test]
fn a_file_without_fonts_is_not_installed() {
    let folder = Folder::new("none");
    let store = Store::open(&folder.0).unwrap();
    assert!(matches!(store.install(&document("|abc", LEFT, 1)), Err(StoreError::NothingFound)));
    assert!(!folder.0.exists());
}

#[test]
fn a_document_tells_the_fonts_it_misses() {
    let document = Document::open(&document("|abc", LEFT, 1)).unwrap();
    let mut resources = Resources::default();
    let modern = Missing { family: "Modern".into(), size: 10, style: FontStyle::Regular };
    assert_eq!(document.missing(&resources), std::slice::from_ref(&modern));
    // Widths alone show nothing without the pictures of another font.
    resources.fonts.add(&widths(1, 340)).unwrap();
    assert_eq!(document.missing(&resources), [modern]);
    resources.fonts.add(&pictures(2, 6, 300)).unwrap();
    assert_eq!(document.missing(&resources), []);
}

#[test]
fn bar_line_and_pie_charts_and_joined_shapes_show_what_they_are_made_of() {
    let (_, class, record, _) = made::real_shapes().remove(0);
    let line = [(class, record)];
    let alone = shape(&made::drawing(&line));
    for chart in [27, 32, 37, 30] {
        assert_eq!(shape(&made::chart(chart, &line)), alone);
    }
}

#[test]
fn an_ellipse_a_point_high_has_no_outline() {
    let ellipse = |height| (34, vec![8, 8, 40, height, 2, 0x1000, 0, 1, 1, 1, 0, 0]);
    assert_eq!(shape(&made::drawing(&[ellipse(1)])), shape(&made::drawing(&[])));
    assert_ne!(shape(&made::drawing(&[ellipse(2)])), shape(&made::drawing(&[])));
}

#[test]
fn a_very_small_ellipse_is_fuller_on_its_left() {
    // At 18 and 19 on the page.
    let black = shape(&made::drawing(&[(34, vec![8, 8, 2, 2, 1, 0x1000, 0x4000, 1, 1, 1, 0, 0])]));
    assert_eq!(black, [(19, vec![18, 20]), (20, vec![18, 21]), (21, vec![18, 20]), (22, vec![])]);
}

#[test]
fn a_very_small_curve_ends_as_soon_as_the_workstation_thinks_it_is_there() {
    let curve = |points: [u16; 6]| shape(&made::drawing(&[(33, [&[8, 8, 4, 4, 1, 0x1240, 0, 1][..], &points, &[27146, 0]].concat())]));
    let turning = curve([1, 0, 0, 3, 3, 3]);
    let straight = curve([0, 0, 1, 1, 2, 2]);
    assert_eq!(turning, [(19, vec![19, 20]), (22, vec![20, 22]), (23, vec![])]);
    assert_eq!(straight, [(18, vec![18, 19]), (20, vec![19, 20]), (21, vec![20, 21]), (22, vec![])]);
}

#[test]
fn on_globalview_for_x_a_curve_has_square_ends_where_others_round_them() {
    let file = made::drawing(&[(33, [&[8, 8, 16, 16, 6, 0x1480, 0, 1][..], &[0, 0, 16, 0, 16, 16, 27146, 0]].concat())]);
    let last = |rows: Vec<(i32, Vec<i32>)>| rows.iter().rev().find(|(_, row)| !row.is_empty()).map(|(_, row)| row[row.len() - 1] - row[0]);
    assert_eq!([shape(&file), shape(&made::in_bytes(&file))].map(last), [Some(4), Some(6)]);
}

#[test]
fn only_the_gray_of_an_ellipse_covers_what_is_below_it() {
    let filled = |class, shade| (class, vec![8, 8, 40, 40, 1, 0, shade, 1, 1, 1, 0, 0]);
    let (black, gray, lines) = (0x4000, 0x2000, 0x0200);
    let over = |class, shade| shape(&made::drawing(&[filled(34, black), filled(class, shade)]));
    let below = shape(&made::drawing(&[filled(34, black)]));
    assert_eq!(over(34, gray), shape(&made::drawing(&[filled(34, gray)])));
    assert_eq!(over(34, lines), below);
    assert_ne!(over(40, gray), shape(&made::drawing(&[filled(40, gray)])));
}

#[test]
fn a_grid_shows_in_its_frame_but_not_on_what_hides_it() {
    let rows = |shapes: &[(u16, Vec<u16>)], looks| shape(&made::grid(shapes, [looks, 8, 0, 0]));
    let [dots, pluses, rulers] = [0, 0x1000, 0x2000].map(|looks| rows(&[], looks));
    // Each eighth pixel, a pixel wide, but none on the frame's edge.
    let first = |rows: &[(i32, Vec<i32>)]| rows.iter().find(|row| !row.1.is_empty()).unwrap().clone();
    let (top, across) = first(&dots);
    assert_eq!(across.len(), 2 * (100 - 1) / 8);
    assert_eq!([across[1] - across[0], across[2] - across[0]], [1, 8]);
    // Of the pluses on the edge the lower arms show.
    assert_eq!(first(&pluses).0, top - 7);
    // Rulers begin on the edge: long marks are 8 pixels, the others 4.
    let marks = |rows: &[(i32, Vec<i32>)], y| rows.iter().rfind(|row| row.0 <= y).unwrap().1.len() / 2;
    assert_eq!([0, 4].map(|y| marks(&rulers, first(&rulers).0 + y)), [12, 2]);
    assert!(rows(&[], 0x8000).is_empty());
    // On black the grid is white.
    let black = [(40, vec![8, 8, 40, 40, 1, 0, 0x4000, 1, 1, 1, 0, 0])];
    assert_ne!(rows(&black, 0), rows(&black, 0x8000));
    let frame = |looks, color| (35, vec![0, 0, 100, 59, 0, 0, 0, 0, 0, 0, 0, looks, 0, color, 0x8000, 8, 0, 0]);
    assert!(rows(&[frame(0, 0)], 0).is_empty());
    const NO_COLOR: u16 = 0x7FFF;
    for shows_through in [frame(0x100, 0), frame(0, NO_COLOR)] {
        assert_eq!(rows(&[shows_through], 0), dots);
    }
    // One in a group hides it only if the group says so.
    assert_eq!(shape(&made::framed(&[frame(0, 0)], Some(30), [0, 8, 0, 0])), dots);
}

/// The colors of a page's rows, without the white ones.
fn colored(document: &[u8]) -> Vec<Vec<[u8; 3]>> {
    let picture = opened(document).draw(0, &Resources::default(), View::Printed).unwrap();
    let rows = picture.pixels.chunks(picture.size.width as usize);
    rows.map(|row| row.iter().copied().filter(|&p| p != [255; 3]).collect::<Vec<_>>()).filter(|row| !row.is_empty()).collect()
}

/// White, black, and two colors GlobalView shows as they are.
const FOUR: [[u16; 3]; 4] = [[10_000, 0, 0], [0, 0, 0], [5000, 0, 0], [5000, 0, 0]];

#[test]
fn a_picture_in_colors_shows_each_dot_in_the_one_nearest_to_its_own() {
    let gray = palette::shown([5000, 0, 0]);
    assert_eq!(colored(&made::color_picture(0, FOUR)), [[gray, [0; 3]], [[0; 3], gray]]);
}

#[test]
fn a_picture_with_damaged_colors_is_left_out() {
    let whole = made::color_picture(0, FOUR);
    let header = whole.windows(6).position(|w| w == [0, 2, 0, 4, 0, 1]).unwrap();
    for (at, to) in [(1, 3), (1, 16), (1, 0), (2, 0xFF), (3, 0)] {
        let mut damaged = whole.clone();
        damaged[header + at] = to;
        assert!(colored(&damaged).is_empty(), "{at} {to}");
    }
}

#[test]
fn a_color_turned_around_twice_is_itself_and_one_the_display_lacks_turns_black() {
    for color in [[255; 3], [0; 3], [228, 229, 227]] {
        assert_ne!(palette::turned(color), color);
        assert_eq!(palette::turned(palette::turned(color)), color);
    }
    assert_eq!(palette::turned([1, 2, 3]), [0; 3]);
}

#[test]
fn a_page_as_high_as_a_long_table_is_shown() {
    let page = |height: u16| opened(&changed(document("|ab", LEFT, 1), &[0, 120, 0, 80], 2, height.to_be_bytes()[0])).page_size(0).map(|size| size.height);
    assert_eq!(page(5000), Ok(5000 / 256 * 256 + 80));
}

#[test]
fn a_button_out_of_use_has_dots_all_over_it() {
    let button = |works| (29, vec![8, 8, 40, 40, 0, 0, 0, 0, 0, 0, 0, 0x1000, 1, 0, 0x8000, 8, 0, 0, 0, 0, 0, works]);
    let [works, out_of_use] = [1, 0].map(|works| inked(&made::drawing(&[button(works)])).len());
    assert_eq!([works, out_of_use], [0, 20]);
}

#[test]
fn text_in_place_of_an_image_has_no_margin() {
    let [plain, image] = [0, 0x4000].map(|looks| inked(&made::text_frame(looks, "|ab"))[0]);
    assert_eq!((plain.0 - image.0, plain.1 - image.1), (4, 4));
}

#[test]
fn the_lines_of_a_revision_are_red() {
    const RED: [u8; 3] = [255, 6, 5];
    let red = |mark| colored(&styled(&[(2, "|ab")], RIGHT_TAB, [0, mark, 0, 0])).iter().any(|row| row.contains(&RED));
    assert_eq!([0, 0x2000, 0x8000, 0x4000].map(red), [false, true, true, false]);
}

#[test]
fn a_letter_one_file_lacks_is_taken_from_another_with_the_same_font() {
    let whole = pictures(1, 10, TEN);
    let lacking = made::without(b'b', made::twice(&pictures(1, 10, TEN)));
    let text = document("|ab", LEFT, 1);
    let fonts = [lacking, whole];
    assert_ne!(drawn(&text, &fonts[..1]), drawn(&text, &fonts[1..]));
    assert_eq!(drawn(&text, &fonts), drawn(&text, &fonts[1..]));
}

#[test]
fn a_font_is_found_whether_or_not_it_says_that_it_has_serifs() {
    let text = document("|ab", LEFT, 1);
    let whole = pictures(1, 10, TEN);
    assert_eq!(drawn(&text, &[made::without_serifs(whole.clone())]), drawn(&text, &[whole]));
}

#[test]
fn a_point_is_35_micas_long_if_the_document_says_so() {
    let scale = |looks| Beside::read(|number| (number == 4374).then(|| vec![0, 0, 0, 0, 0, 0, looks])).scale();
    assert_eq!([0, 0x40].map(scale), [Some(text::Scale::Whole), Some(text::Scale::Exact)]);
    assert_eq!(Beside::default().scale(), None);
}

#[test]
fn a_letter_wider_than_its_line_is_not_shown() {
    assert_eq!(drawn(&made::narrow("|ab"), &[pictures(1, 10, TEN)]).len(), 2);
    assert!(drawn(&made::narrow("|ab"), &[pictures(1, 10, 2 * TEN)]).is_empty());
}

#[test]
fn a_line_ends_between_a_latin_letter_and_a_japanese_one_only_if_that_does_not_fit() {
    const KANA: u16 = 0x2422;
    assert!(breaks::may_end_before(u16::from(b'a'), KANA));
    assert!(!breaks::may_end_before(KANA, KANA) && !breaks::may_end_before(u16::from(b'-'), KANA) && !breaks::may_end_before(KANA, u16::from(b'a')));
}

#[test]
fn a_button_of_an_odd_line_has_its_upper_corners_cut_a_row_less() {
    let button = |thickness| (29, vec![8, 8, 40, 40, 0, 0, 0, 0, 0, 0, thickness, 0x1000, 1, 0, 0x8000, 8, 0, 0, 0, 0, 0, 1]);
    let rows = |thickness| shape(&made::drawing(&[button(thickness)]));
    let begins = |rows: Vec<(i32, Vec<i32>)>| [rows[0].1[0], rows[rows.len() - 2].1[0]];
    let [top, bottom] = begins(rows(1));
    assert_eq!(top + 1, bottom);
    let [top, bottom] = begins(rows(2));
    assert_eq!(top, bottom);
}

fn square(dark: u16) -> made::Form {
    made::Form::Area { dark, corners: [10.0, 40.0, 30.0, 40.0, 30.0, 20.0] }
}

#[test]
fn a_drawing_is_found_whatever_the_number_of_its_segment() {
    let drawn = shape(&made::illustration(4, &[square(made::BLACK)], made::Grid::None));
    // The frame is 10 points from the page's left and 11 from its top.
    assert_eq!(drawn, [(30, vec![20, 40]), (50, vec![])]);
    assert_eq!(shape(&made::illustration(3, &[square(made::BLACK)], made::Grid::None)), drawn);
    assert_eq!(shape(&made::illustration(5, &[square(made::BLACK)], made::Grid::None)), drawn);
}

#[test]
fn a_drawing_of_pro_illustrator_2_reads_as_a_later_one() {
    // ViewPoint shows the pin of a grid, but not its axes.
    for (grid, later) in [(made::Grid::None, made::Grid::None), (made::Grid::Axes, made::Grid::Hidden)] {
        assert_eq!(shape(&made::older_illustration(grid)), shape(&made::illustration(4, &[square(made::BLACK)], later)));
    }
}

#[test]
fn the_pin_of_a_drawing_shows_only_where_it_has_a_grid() {
    assert_eq!(shape(&made::illustration(4, &[], made::Grid::None)), []);
    assert_ne!(shape(&made::illustration(4, &[], made::Grid::Hidden)), []);
}

#[test]
fn a_pin_stands_out_of_its_frame_on_the_left_and_above_but_not_elsewhere() {
    let pixels = |pin| {
        let picture = Document::open(&made::pinned(pin)).unwrap().draw(0, &Resources::default(), View::Printed).unwrap();
        picture.pixels.iter().filter(|p| **p == [0; 3]).count()
    };
    let whole = pixels([50.0, 30.0]);
    // The upper left corner, and the lower right one.
    assert_eq!(pixels([6.0, 53.0]), whole);
    assert!(pixels([104.0, 3.0]) < whole);
}

#[test]
fn a_document_set_to_outlines_shows_its_drawings_without_fills() {
    let file = made::illustration(4, &[square(made::BLACK)], made::Grid::None);
    let ink = |flags: u16| {
        // What two parts of the editor keep, the second one's flags last.
        let mut kept = vec![0; 18];
        kept.extend([5, 1, 0x42, 0, 13, 4, 0x42A, 5, 0, 0, 0, 0, 0, flags]);
        let picture = Document::open(&file).unwrap().with(&Beside::read(|number| (number == 4374).then(|| kept.clone()))).draw(0, &Resources::default(), View::Printed).unwrap();
        picture.pixels.iter().filter(|p| **p == [0; 3]).count()
    };
    // An area of 20 by 20 pixels, and a line around it.
    assert_eq!((ink(0), ink(0x8000)), (400, 80));
}

#[test]
fn the_dots_of_a_drawings_grid_turn_what_they_stand_on() {
    let draw = |forms: &[made::Form], grid| Document::open(&made::illustration(4, forms, grid)).unwrap().draw(0, &Resources::default(), View::Printed).unwrap();
    let dark = |picture: &Picture, x: i32, y: i32| picture.pixels[(y * picture.size.width + x) as usize] == [0; 3];
    // The grid's middle is at 50 and 29 in the frame, which is at 10 and 11.
    let shown = draw(&[square(made::BLACK)], made::Grid::Shown);
    assert!(dark(&shown, 90, 30) && dark(&shown, 90, 50) && !dark(&shown, 91, 30) && !dark(&shown, 90, 31));
    assert!(!dark(&shown, 30, 40) && dark(&shown, 31, 40));
    for grid in [made::Grid::Hidden, made::Grid::Loose] {
        let hidden = draw(&[square(made::BLACK)], grid);
        assert!(!dark(&hidden, 90, 30) && dark(&hidden, 30, 40));
    }
}

#[test]
fn the_axes_of_a_grid_have_a_dot_every_four_pixels_at_least() {
    let axes = Document::open(&made::illustration(4, &[], made::Grid::Axes)).unwrap().draw(0, &Resources::default(), View::Printed).unwrap();
    let dark = |x: i32, y: i32| axes.pixels[(y * axes.size.width + x) as usize] == [0; 3];
    // They cross at 88 of the frame's 100 points and 44 of its 59 from below.
    let row: Vec<i32> = (60..108).filter(|&x| dark(x, 25)).collect();
    assert_eq!(row, (0..12).map(|n| 62 + 4 * n).collect::<Vec<_>>());
    assert_eq!((20..60).filter(|&y| dark(98, y)).collect::<Vec<_>>(), (0..10).map(|n| 21 + 4 * n).collect::<Vec<_>>());
}

#[test]
fn a_picture_in_a_drawing_is_as_large_as_its_place_there() {
    let drawn = shape(&made::illustration(4, &[made::Form::Image([20.0, 50.0, 40.0, 38.0])], made::Grid::None));
    // The frame is 10 points from the page's left and 11 from its top.
    assert_eq!(drawn, [(20, vec![30, 50]), (32, vec![])]);
}

#[test]
fn a_gray_area_moved_by_a_point_keeps_its_pattern_on_the_page() {
    let gray = |by: f32| {
        let corners = [10.0 + by, 40.0, 30.0 + by, 40.0, 30.0 + by, 20.0];
        Document::open(&made::illustration(4, &[made::Form::Area { dark: made::GRAY, corners }], made::Grid::None)).unwrap().draw(0, &Resources::default(), View::Printed).unwrap()
    };
    let (here, there) = (gray(0.0), gray(1.0));
    let row = |picture: &Picture| (21..40).map(|x| picture.pixels[(35 * picture.size.width + x) as usize]).collect::<Vec<_>>();
    assert_eq!(row(&here), row(&there));
    assert!(row(&here).contains(&[0; 3]) && row(&here).contains(&[0xFF; 3]));
}

#[test]
fn a_shape_that_leads_too_far_for_the_workstations_numbers_is_not_drawn() {
    let area = |y: f32| shape(&made::illustration(4, &[made::Form::Area { dark: made::BLACK, corners: [10.0, 40.0, 30.0, 41.0, 30.0, y] }], made::Grid::None));
    assert_ne!(area(-20_000.0), []);
    assert_eq!(area(-500_000.0), []);
}

#[test]
fn a_small_point_is_black_whatever_its_color() {
    let point = |dark| shape(&made::illustration(4, &[made::Form::Point { dark, at: [20.0, 30.0], width: 5.0 }], made::Grid::None));
    assert_ne!(point(made::BLACK), []);
    assert_eq!(point(made::GRAY), point(made::BLACK));
}

#[test]
fn a_diagram_of_docuteam_is_a_drawing_whose_white_points_do_not_show() {
    let point = |dark| made::Form::Point { dark, at: [20.0, 30.0], width: 5.0 };
    let drawn = |form| shape(&made::diagram(&[form]));
    assert_eq!(drawn(square(made::BLACK)), shape(&made::illustration(4, &[square(made::BLACK)], made::Grid::None)));
    assert_ne!(drawn(point(made::BLACK)), []);
    assert_eq!(drawn(point(0)), []);
    assert_ne!(shape(&made::illustration(4, &[point(0)], made::Grid::None)), []);
}

#[test]
fn the_pictures_of_small_points_are_found_in_a_file_and_drawn() {
    let folder = Folder::new("points");
    let store = Store::open(&folder.0).unwrap();
    let software = [vec![7; 99], made::points(), vec![7; 99]].concat();
    assert_eq!(store.install(&software).unwrap(), Added { points: 1, ..Added::default() });
    assert_eq!(store.install(&software).unwrap(), Added { known: 1, ..Added::default() });
    let document = Document::open(&made::illustration(4, &[made::Form::Point { dark: made::BLACK, at: [20.0, 30.0], width: 6.0 }], made::Grid::None)).unwrap();
    let picture = document.draw(0, &store.resources(), View::Printed).unwrap();
    // The picture made for this test is a line down its left side.
    assert_eq!(picture.pixels.iter().filter(|p| **p == [0; 3]).count(), 6);
}

#[test]
fn an_arc_goes_the_way_of_its_corners_unless_it_is_turned() {
    let half = |turned| {
        let corners = [20.0, 50.0, 60.0, 50.0, 60.0, 10.0];
        shape(&made::illustration(4, &[made::Form::Half { corners, from: [20.0, 30.0], to: [60.0, 30.0], turned, line: 0.0 }], made::Grid::None))
    };
    // The upper half ends at the middle, 40 pixels down, and the lower one
    // begins there.
    assert_eq!((half(false)[0].0, half(false).last().unwrap().0), (20, 40));
    assert_eq!((half(true)[0].0, half(true).last().unwrap().0), (40, 60));
}

#[test]
fn a_text_in_a_drawing_stands_inside_its_margins() {
    let drawn = inked(&made::illustration(4, &[made::Form::Text([30.0, 40.0, 70.0, 20.0])], made::Grid::None));
    // The frame is at 10, the text's box at 30 in it, and a margin is 4.
    assert_eq!(drawn.iter().map(|at| at.1).min(), Some(44));
}

/// Which pixels a line through these places darkens, row by row.
fn traced(places: &[(f32, f32)], closed: bool, line: pen::Line<'_>) -> Vec<String> {
    let mut picture = Picture::new(Size { width: 24, height: 16 });
    let spots: Vec<_> = places.iter().map(|&(x, y)| pen::Spot::new(x, y)).collect();
    let path = if closed { pen::Path::closed(spots[0], &spots[1..]) } else { pen::Path { start: spots[0], steps: spots[1..].iter().map(|&at| pen::Step::Line(at)).collect(), closed: false } };
    pen::Pen { picture: &mut picture, origin: (0, 0), turning: draw::Turning::Opposite, form: text::Form::Words }.stroke(&path, line, draw::Paint::Solid([0; 3]));
    picture.pixels.chunks(24).map(|row| row.iter().map(|&p| if p == [0; 3] { '#' } else { '.' }).collect()).collect()
}

#[test]
fn a_shape_has_whole_corners_where_a_line_that_turns_has_cut_ones() {
    let corners = [(4.0, 4.0), (18.0, 4.0), (18.0, 12.0), (4.0, 12.0)];
    let line = |join| pen::Line { width: 4.0, cap: pen::Cap::Flat, join, dashes: &[] };
    let (whole, cut) = (traced(&corners, true, line(pen::Join::Corner)), traced(&corners, true, line(pen::Join::Cut)));
    assert_eq!(whole[2], "..##################....");
    assert!(cut[2].starts_with("...") && !cut[2].starts_with("...#"), "{}", cut[2]);
    assert_eq!(whole[8], cut[8]);
}

#[test]
fn a_round_end_goes_half_its_width_beyond_a_line_and_narrows() {
    let line = |cap| pen::Line { width: 6.0, cap, join: pen::Join::Cut, dashes: &[] };
    let dark = |rows: &[String]| rows.iter().map(|row| row.matches('#').count()).collect::<Vec<_>>();
    let [flat, round, square] = [pen::Cap::Flat, pen::Cap::Round, pen::Cap::Square].map(|cap| dark(&traced(&[(6.0, 8.0), (16.0, 8.0)], false, line(cap))));
    assert_eq!((flat[8], round[8], square[8]), (10, 16, 16));
    assert!(flat[5] < round[5] && round[5] < square[5]);
}

#[test]
fn a_line_without_length_is_a_dot_if_its_ends_have_a_shape() {
    let dark = |cap| traced(&[(8.0, 8.0), (8.0, 8.0)], false, pen::Line { width: 6.0, cap, join: pen::Join::Cut, dashes: &[] }).iter().map(|row| row.matches('#').count()).sum::<usize>();
    let [flat, round, square] = [pen::Cap::Flat, pen::Cap::Round, pen::Cap::Square].map(dark);
    assert_eq!((flat, square), (0, 36));
    assert!((20..36).contains(&round), "{round}");
}

#[test]
fn a_closed_line_goes_back_to_where_it_began_and_is_printed_without_the_way_back() {
    let near = [(4.0, 4.0), (18.0, 4.0), (18.0, 12.0), (4.001, 4.001)].map(|(x, y)| pen::Spot::new(x, y));
    let path = pen::Path::closed(near[0], &near[1..]);
    assert_eq!(path.flat(1).steps.len(), path.steps.len());
}

#[test]
fn a_dash_goes_on_around_a_corner() {
    let line = pen::Line { width: 2.0, cap: pen::Cap::Flat, join: pen::Join::Cut, dashes: &[6.0, 4.0] };
    let rows = traced(&[(2.0, 3.0), (15.0, 3.0), (15.0, 15.0)], false, line);
    assert_eq!(rows[2], "..######....####........");
    assert_eq!(rows[4], "..............##........");
    assert_eq!(rows[7], "........................");
}

#[test]
fn a_dash_goes_on_where_a_closed_shape_ends() {
    let shape = |dashes| traced(&[(12.0, 2.0), (18.0, 13.0), (6.0, 13.0)], true, pen::Line { width: 3.0, cap: pen::Cap::Flat, join: pen::Join::Cut, dashes });
    assert_eq!(shape(&[1000.0, 1.0]), shape(&[]));
}

#[test]
fn the_dashes_of_a_closed_shape_go_clockwise_from_its_upper_left_corner() {
    let line = pen::Line { width: 1.0, cap: pen::Cap::Flat, join: pen::Join::Corner, dashes: &[5.0, 3.0] };
    let mut corners = [(2.0, 2.0), (21.0, 2.3), (21.0, 13.0), (2.0, 13.0)];
    let drawn = traced(&corners, true, line);
    assert!(drawn[2].starts_with("..#####...#####"), "{}", drawn[2]);
    for _ in 0..4 {
        corners.rotate_left(1);
        assert_eq!(traced(&corners, true, line), drawn);
    }
    corners.reverse();
    assert_eq!(traced(&corners, true, line), drawn);
}

#[test]
fn a_thin_line_that_leaves_its_frame_is_cut_at_the_edge() {
    let line = pen::Line { width: 1.0, cap: pen::Cap::Flat, join: pen::Join::Cut, dashes: &[] };
    let inside = traced(&[(2.0, 2.0), (22.0, 12.0)], false, line);
    let beyond = traced(&[(2.0, 2.0), (4002.0, 2002.0)], false, line);
    assert_eq!(inside[4], beyond[4]);
    assert!(beyond[12].ends_with("##") || beyond[12].ends_with("#."), "{}", beyond[12]);
    assert_eq!(traced(&[(-50.0, -9.0), (50.0, -9.0)], false, line), traced(&[(0.0, 40.0), (9.0, 40.0)], false, line));
}

/// What GlobalView for X shows of a frame whose corner is at (2, 1).
fn shown_by_x(draw: impl FnOnce(&mut GvxScreen<'_>)) -> Vec<String> {
    let (mut picture, points) = (Picture::new(Size { width: 24, height: 12 }), Points::default());
    draw(&mut GvxScreen::new(&mut picture, stroke::Area { x: 2, y: 1, width: 22, height: 11 }, &points));
    let letter = |p: &[u8; 3]| match *p {
        [0, 0, 0] => '#',
        [0xFF, 0xFF, 0xFF] => '.',
        _ => '+',
    };
    picture.pixels.chunks(24).map(|row| row.iter().map(letter).collect()).collect()
}

const BLACK: imager::Ink = imager::Ink::Line(imager::Shade::BLACK);

#[test]
fn on_globalview_for_x_an_upright_line_covers_whole_pixels_and_a_slanted_one_goes_along_its_nib() {
    let line = |width, cap| pen::Line { width, cap, join: pen::Join::Cut, dashes: &[] };
    // Halves go down and to the right.
    let level = shown_by_x(|x| x.straight([[4.0, 3.0], [4.0, 9.0]], line(3.0, pen::Cap::Flat), BLACK));
    assert_eq!(level.iter().map(|row| row.matches('#').count()).collect::<Vec<_>>(), [0, 0, 0, 0, 6, 6, 6, 0, 0, 0, 0, 0]);
    assert_eq!(level[4], ".....######.............");
    let square = shown_by_x(|x| x.straight([[4.0, 3.0], [4.0, 9.0]], line(3.0, pen::Cap::Square), BLACK));
    assert_eq!(square[4], "....#########...........");
    let slanted = shown_by_x(|x| x.straight([[0.5, 0.5], [6.5, 18.5]], line(1.0, pen::Cap::Flat), BLACK));
    assert!(slanted[2..7].iter().all(|row| row.contains("###")), "{slanted:#?}");
}

#[test]
fn a_drawing_is_shown_as_the_software_that_stored_it_shows_it() {
    let file = made::illustration(4, &[made::Form::Area { dark: made::GRAY, corners: [10.0, 10.0, 50.0, 10.0, 50.0, 40.0] }], made::Grid::None);
    let draw = |file: &[u8]| Document::open(file).unwrap().draw(0, &Resources::default(), View::Printed).unwrap();
    assert_ne!(draw(&file).pixels, draw(&made::in_bytes(&file)).pixels);
}

#[test]
fn on_globalview_for_x_a_small_point_exactly_between_two_pixels_is_shown_at_the_even_one() {
    let folder = Folder::new("points-of-x");
    let store = Store::open(&folder.0).unwrap();
    store.install(&made::points()).unwrap();
    // The picture is a line down its left side.
    let first = |x: f32| {
        let mut picture = Picture::new(Size { width: 24, height: 12 });
        let resources = store.resources();
        assert!(GvxScreen::new(&mut picture, stroke::Area { x: 1, y: 0, width: 23, height: 12 }, &resources.points).symbol([x, 0.0], 6.0, 1, BLACK));
        picture.pixels.iter().position(|p| *p == [0; 3])
    };
    assert_eq!([3.5, 4.5, 5.5].map(first), [Some(5), Some(5), Some(7)]);
}

#[test]
fn on_globalview_for_x_a_pin_shows_the_neighbors_of_the_colors_and_stays_in_its_frame() {
    let rows = |shown: text::Color| {
        let mut picture = Picture::new(Size { width: 6, height: 3 });
        picture.pixels.fill(shown);
        let frame = stroke::Area { x: 2, y: 0, width: 4, height: 3 };
        picture.cut(frame);
        GvxScreen::new(&mut picture, frame, &symbols::Points::default()).pen().turned((0, 1), &[0xF000, 0, 0, 0]);
        picture.pixels[6..12].to_vec()
    };
    let (blue, beside) = ([36, 76, 146], [25, 106, 175]);
    assert_eq!(rows(blue), [blue, blue, beside, beside, blue, blue]);
    assert_eq!(rows([255; 3])[2], [0; 3]);
}

#[test]
fn on_globalview_for_x_a_slight_s_is_not_taken_for_a_bow() {
    let line = pen::Line { width: 1.0, cap: pen::Cap::Flat, join: pen::Join::Corner, dashes: &[] };
    let path = pen::Path { start: [4.0, 0.0], steps: vec![pen::Step::Bezier([4.16, 6.0], [3.84, 12.0], [4.0, 18.0])], closed: false };
    assert_eq!(shown_by_x(|x| x.stroke(&path, line, BLACK))[4..6], ["...........#########....", "..#########............."]);
}

#[test]
fn on_globalview_for_x_dashes_are_as_long_wherever_they_begin() {
    let line = pen::Line { width: 1.0, cap: pen::Cap::Flat, join: pen::Join::Corner, dashes: &[4.0, 3.0] };
    let path = pen::Path { start: [2.5, 0.0], steps: vec![pen::Step::Line([2.5, 20.0])], closed: false };
    assert_eq!(shown_by_x(|x| x.stroke(&path, line, BLACK))[3], "..####...####...####....");
}

#[test]
fn on_globalview_for_x_a_color_covers_what_is_under_it_and_gray_is_black_dots() {
    let area = |shade, texture, opaque| shown_by_x(|x| x.rectangle([0.0, 0.0], [20.0, 9.0], imager::Ink::Inside(imager::Inside { shade, texture, opaque })));
    let gray = imager::Shade { dark: 0.3, hue: [0.0; 2] };
    let count = |rows: &[String], c| rows.iter().map(|row| row.matches(c).count()).sum::<usize>();
    let dots = area(gray, imager::PLAIN, false);
    assert!(count(&dots, '#') > 0 && count(&dots, '+') == 0);
    assert_eq!(count(&area(gray, imager::PLAIN, true), '+'), 180);
    assert_eq!(count(&area(imager::Shade { hue: [0.3, 0.0], ..gray }, imager::PLAIN, false), '+'), 180);
    // The first texture lies in black upon the color.
    let striped = area(gray, imager::PLAIN & !0xC000, true);
    assert!(count(&striped, '#') > 0 && count(&striped, '#') + count(&striped, '+') == 180);
}

#[test]
fn a_canvas_is_shown_dot_for_dot_in_black_and_white() {
    let file = made::canvas(40, 3, |x, y| x == 39 || y == 1);
    let picture = Canvas::open(&file).unwrap().draw().unwrap();
    assert_eq!(picture.size, Size { width: 40, height: 3 });
    for (at, pixel) in picture.pixels.iter().enumerate() {
        let black = at % 40 == 39 || at / 40 == 1;
        assert_eq!(*pixel, if black { [0; 3] } else { [0xFF; 3] }, "{at}");
    }
}

/// White, a red, and one that is no color of the screen but near its yellow.
const FEW: [[i16; 3]; 3] = [[10_000, 0, 0], [2530, 5000, 2500], [9300, 20, 4900]];

#[test]
fn a_canvas_in_color_is_shown_in_the_nearest_colors_of_the_screen_however_it_holds_its_dots() {
    let number = |x: u16, y: u16| ((x + y) % 3) as u8;
    for held in [made::Dots::Bytes, made::Dots::Bits(2), made::Dots::Bits(4), made::Dots::Bits(8)] {
        let picture = Canvas::open(&made::color_canvas(5, 2, &FEW, held, number)).unwrap().draw().unwrap();
        const SHOWN: [[u8; 3]; 3] = [[255; 3], [255, 6, 5], [255, 255, 0]];
        assert_eq!(picture.pixels, [0, 1, 2, 0, 1, 1, 2, 0, 1, 2].map(|number| SHOWN[number]));
    }
}

#[test]
fn a_canvas_with_a_dot_of_no_color_is_refused() {
    let file = made::color_canvas(5, 2, &FEW, made::Dots::Bits(2), |_, _| 3);
    assert_eq!(Canvas::open(&file).err(), Some(DocumentError::Damaged("a canvas's dots")));
}

#[test]
fn a_canvas_that_lacks_dots_or_says_another_width_is_refused() {
    let file = made::canvas(40, 3, |_, _| true);
    let cut = &file[..file.len() - 10];
    assert_eq!(Canvas::open(cut).err(), Some(DocumentError::Damaged("it ends early")));
    let mut other = file.clone();
    let width = file.windows(2).position(|w| w == [0, 1]).unwrap() + 3;
    other[width] = 39;
    assert_eq!(Canvas::open(&other).err(), Some(DocumentError::Damaged("a canvas's dots")));
    assert_eq!(Canvas::open(b"Interpress/Xerox/2.0 ").err(), Some(DocumentError::NotADocument));
}

#[test]
fn on_globalview_for_x_parts_of_one_line_that_go_around_opposite_ways_leave_a_hole() {
    let line = pen::Line { width: 1.0, cap: pen::Cap::Flat, join: pen::Join::Corner, dashes: &[] };
    let path = pen::Path::closed([6.0, 3.5], &[[0.0, 3.5], [3.5, 7.5]]);
    let shown = shown_by_x(|x| x.stroke(&path, line, BLACK));
    assert_eq!(shown[6..8], [".....##.................", "........................"]);
}

#[test]
fn on_globalview_for_x_the_first_dash_of_a_closed_line_is_drawn_again_as_one_of_its_own() {
    let line = pen::Line { width: 1.0, cap: pen::Cap::Flat, join: pen::Join::Corner, dashes: &[4.0, 28.0] };
    // Around it is 32 long, so it closes in the gap behind its only dash.
    let closed = pen::Path::closed([2.0, 2.0], &[[2.0, 12.0], [8.0, 12.0], [8.0, 2.0]]);
    let dash = |steps| nib::stroke(&pen::Path { start: [2.0, 2.0], steps, closed: false }, pen::Line { dashes: &[], ..line }).len();
    let to = |place| pen::Step::Line(place);
    let again = dash(vec![to([2.0, 2.0]), to([2.0, 6.0])]);
    assert_eq!(nib::stroke(&closed, line).len(), dash(vec![to([2.0, 6.0])]) + again);
}

#[test]
fn on_globalview_for_x_the_zero_of_a_drawing_loses_digits_on_the_page() {
    let frame = stroke::Area { x: 300, y: 5, width: 20, height: 20 };
    let at = [1.0e-6, 7.5];
    assert_eq!(GvxScreen::zero(at, frame), [0.0, 7.5]);
    assert_eq!(imager::Screen::zero(at, frame), at);
}

#[test]
fn on_globalview_for_x_the_border_of_a_rectangle_keeps_a_width_a_little_above_one() {
    let border = |width| {
        let outline = made::Form::Outline { corners: [10.3, 10.3, 50.0, 10.3, 50.0, 40.0], width };
        let file = made::in_bytes(&made::illustration(4, &[outline], made::Grid::None));
        Document::open(&file).unwrap().draw(0, &Resources::default(), View::Printed).unwrap().pixels
    };
    assert_eq!(border(0.5), border(1.0));
    assert_ne!(border(1.15), border(1.0));
}

#[test]
fn a_line_that_begins_behind_its_right_margin_is_not_shown() {
    let shown = |file: &[u8]| Document::open(file).unwrap().text(0, &Resources::default()).unwrap().len();
    assert_eq!([shown(&made::no_room("ab")), shown(&made::in_bytes(&made::no_room("ab")))], [0; 2]);
    assert_eq!(shown(&made::in_bytes(&made::document("ab", made::LEFT, 1))), 1);
}

#[test]
fn on_globalview_for_x_the_line_around_a_closed_shape_is_not_joined_where_it_began() {
    let shown = |from, to| {
        let half = made::Form::Half { corners: [20.0, 50.0, 60.0, 50.0, 60.0, 10.0], from, to, turned: false, line: 3.0 };
        let file = made::in_bytes(&made::illustration(4, &[half], made::Grid::None));
        let shown = Document::open(&file).unwrap().draw(0, &Resources::default(), View::Printed).unwrap();
        shown.pixels.iter().filter(|pixel| **pixel == [0; 3]).count()
    };
    // A line that is joined there has 1347.
    assert_eq!(shown([40.0, 10.0], [60.0, 30.0]), 1349);
}

#[test]
fn on_globalview_for_x_an_eighth_of_a_dashed_circle_is_one_curve() {
    let line = pen::Line { width: 1.0, cap: pen::Cap::Flat, join: pen::Join::Corner, dashes: &[1000.0, 1.0] };
    let path = pen::Path { start: [0.0, 20.0], steps: vec![pen::Step::Conic([20.0, 20.0], [20.0, 0.0], 0.414_213)], closed: false };
    // Halving each of two curves until it goes on evenly makes so many.
    assert_eq!(nib::stroke(&path, line).len(), 25);
}

#[test]
fn on_globalview_for_x_the_side_of_a_slanted_line_divides_toward_zero() {
    let line = |ends| made::drawing(&[(33, [&[8, 8, 6, 4, 1, ends, 0, 1][..], &[0, 0, 5, 0, 5, 3, 0, 0]].concat())]);
    // Flush at its start and square at its end.
    let file = line(0x1040);
    assert_eq!([shape(&file), shape(&made::in_bytes(&file))].map(|rows| rows[2].clone()), [(21, vec![21, 23]), (21, vec![21, 24])]);
}

#[test]
fn a_quarter_of_an_ellipse_ends_on_its_axis_whatever_its_end_says() {
    let arc = arc::Arc::new([[0.0, 0.0], [0.0, 20.0], [20.0, 20.0]], arc::Way::Up, arc::root);
    let mut ends = Vec::new();
    arc.trace([10.0, 0.0], [10.0, 20.000_01], |_, end, _| ends.push(end));
    assert_eq!(ends, [[20.0, 10.0], [10.0, 20.0]]);
}

#[test]
fn a_quarter_of_an_ellipse_that_begins_at_an_axis_ends_on_the_next_one_too() {
    let arc = arc::Arc::new([[0.0, 0.0], [0.0, 20.0], [20.0, 20.0]], arc::Way::Up, arc::root);
    let mut ends = Vec::new();
    arc.trace([10.0, 20.0], [0.000_01, 10.0], |_, end, _| ends.push(end));
    assert_eq!(ends.last(), Some(&[0.0, 10.0]));
}

#[test]
fn on_globalview_for_x_a_pixel_at_a_side_s_middle_goes_by_the_last_digits() {
    let line = pen::Line { width: 5.017_600_5, cap: pen::Cap::Flat, join: pen::Join::Corner, dashes: &[] };
    let path = pen::Path { start: [84.000_18, 365.000_1], steps: vec![pen::Step::Line([83.999_94, 395.0])], closed: false };
    let last = |outlines: &[nib::Outline], row: i32| nib::runs(outlines, row..row + 1).iter().map(|run| (run.from, run.to)).collect::<Vec<_>>();
    assert_eq!(last(&nib::stroke(&path, line), 81), [(387, 395)]);
    let round = pen::Path { start: [199.000_09, 207.0], steps: vec![pen::Step::Conic([199.000_09, 219.0], [211.000_09, 219.0], 0.414_213)], closed: false };
    assert_eq!(last(&nib::stroke(&round, pen::Line { width: 1.350_000_1, ..line }), 210).last().map(|run| run.1), Some(220));
}

#[test]
fn a_square_root_of_globalview_for_x_ends_after_it_was_near_enough() {
    let off = |x: f32| (f64::from(arc::root_by_x(x)) / f64::from(x).sqrt() - 1.0).abs();
    let worst = (1..5000).map(|n| off(n as f32 * 0.37)).fold(0.0, f64::max);
    assert!(worst < 1e-6, "{worst}");
    assert_eq!([0.0, -1.0, f32::MAX, f32::NAN].map(arc::root_by_x).map(f32::is_finite), [true; 4]);
}

/// A document with another byte in the first place that has these.
pub fn changed(mut document: Vec<u8>, place: &[u8], byte: usize, to: u8) -> Vec<u8> {
    let at = document.windows(place.len()).position(|bytes| bytes == place).unwrap();
    document[at + byte] = to;
    document
}

#[test]
fn viewpoint_underlines_right_below_the_letters() {
    const UNDERLINED: u8 = 0x10;
    let [size, family, ..] = made::face(1).map(u16::to_be_bytes);
    let lined = changed(made::older("|ab"), &[size[0], size[1], family[0] | 0x80, family[1] | 1], 1, size[1] | UNDERLINED);
    let rows = |document: &[u8]| inked(document).into_iter().map(|row| row.0).collect::<Vec<_>>();
    let plain = rows(&made::older("|ab"));
    assert_eq!(rows(&lined), [&plain[..], &[plain[plain.len() - 1] + 1]].concat());
}

#[test]
fn gvx_1_and_xws_underline_right_below_the_letters() {
    let lowest = |software, style| {
        let mut resources = Resources::default();
        resources.fonts.add(&pictures(1, 10, TEN)).unwrap();
        let document = made::styled(&[(style, "|ab")], 0, [0, 1 << 14, 0, 0]);
        let picture = opened(&document).with(&stored_by(software, Some(0x40))).draw(0, &resources, View::Printed).unwrap();
        picture.pixels.iter().rposition(|p| *p == [0; 3]).unwrap() / picture.size.width as usize
    };
    // Style 2 has two lines, with a row between them.
    assert_eq!([7, 4].map(|software| lowest(software, 2) - lowest(software, 1)), [3; 2]);
}

#[test]
fn a_line_under_text_goes_on_in_the_row_below_on_xerox_workstations() {
    let black = |software, width| {
        let mut resources = Resources::default();
        resources.fonts.add(&pictures(1, width, TEN)).unwrap();
        let document = made::styled_in(14, &[(2, "|a")], 0, [0, 1 << 14, 0, 0]);
        let picture = opened(&document).with(&stored_by(software, Some(0x40))).draw(0, &resources, View::Printed).unwrap();
        picture.pixels.iter().filter(|p| **p == [0; 3]).count()
    };
    // The block's strip has 16 pixels.
    assert_eq!([10, 20].map(|width| black(4, width) - black(7, width)), [0, 4]);
}

#[test]
fn a_xerox_workstation_shows_a_small_point_in_its_own_color() {
    let (mut picture, points) = (Picture::new(Size { width: 24, height: 12 }), Points::default());
    let area = stroke::Area { x: 0, y: 0, width: 24, height: 12 };
    let white = |screen: &imager::Screen| imager::Imager::small(screen, imager::Shade::WHITE).dark;
    assert_eq!(white(&imager::Screen::viewpoint(&mut picture, area, &points)), 0.0);
    assert_eq!(white(&imager::Screen::xws(&mut picture, area, &points)), 0.0);
}

#[test]
fn viewpoint_draws_a_thin_line_of_a_drawing_as_an_area_too() {
    let line = |ends| made::Form::Line { ends, width: 1.0, tip: 0, dash: 0.0 };
    let slanted = [line([10.0, 10.0, 40.0, 17.0])];
    let [here, there] = [made::older_drawing(&slanted, made::Grid::None), made::illustration(4, &slanted, made::Grid::None)].map(|document| shape(&document));
    // Elsewhere one of a point is drawn pixel by pixel.
    assert_eq!((&here[0], &there[0]), (&(53, vec![46, 50]), &(53, vec![45, 50])));
}

/// What a shape looks like in documents of one form, on gray paper.
fn sketched(form: text::Form, shape: shape::Shape) -> Vec<String> {
    sketched_with(form, Edition::Later, shape)
}

fn sketched_with(form: text::Form, edition: Edition, shape: shape::Shape) -> Vec<String> {
    const PAPER: [u8; 3] = [0x80; 3];
    let mut picture = Picture::new(Size { width: 12, height: 8 });
    picture.pixels.fill(PAPER);
    let color = |color| if color == 0 { [0xFF; 3] } else { [0; 3] };
    trace::Tracer { picture: &mut picture, origin: Point { x: 1, y: 1 }, color: &color, form, edition }.draw(&shape);
    picture.pixels.chunks(12).map(|row| row.iter().map(|&p| if p == [0; 3] { '#' } else if p == PAPER { '.' } else { '_' }).collect()).collect()
}

const THIN: shape::Line = shape::Line { width: 1, pattern: stroke::Pattern::Solid, color: 1 };

#[test]
fn a_gray_ellipse_covers_what_is_below_it_but_not_on_xerox_workstations() {
    let fill = shape::Fill { pattern: [0xAAAA, 0x5555, 0xAAAA, 0x5555], color: 1, gray: true, ground: None, shade: 2, textures: [false; 5] };
    let ellipse = shape::Shape::Ellipse { area: stroke::Area { x: 0, y: 0, width: 8, height: 6 }, width: 1, line: None, fill: Some(fill) };
    let covers = |form| sketched(form, ellipse).concat().contains('_');
    assert_eq!([text::Form::Words, text::Form::Bytes, text::Form::Short].map(covers), [true, true, false]);
    assert!(!sketched_with(text::Form::Words, Edition::Xws, ellipse).concat().contains('_'));
}

#[test]
fn the_outline_of_a_flat_ellipse_shows_only_on_xerox_workstations() {
    let flat = shape::Shape::Ellipse { area: stroke::Area { x: 0, y: 0, width: 1, height: 2 }, width: 1, line: Some(THIN), fill: None };
    let shows = |form, edition| sketched_with(form, edition, flat).concat().contains('#');
    assert!(shows(text::Form::Short, Edition::Later) && shows(text::Form::Words, Edition::Xws));
    assert!(!shows(text::Form::Words, Edition::Later));
}

#[test]
fn xws_draws_the_square_ends_of_curves_in_white_and_white_lines_in_black() {
    let [near, corner, far] = [[10, 0], [0, 0], [0, 3]].map(|[x, y]| shape::Point { x, y });
    let drawn = |edition, color, ends| {
        let line = shape::Line { color, ..THIN };
        sketched_with(text::Form::Words, edition, shape::Shape::Curve { from: near, control: corner, to: far, sharpness: 27146, line, ends })
    };
    let [square, flush] = [[shape::End::Square; 2], [shape::End::Flush; 2]];
    assert_ne!(drawn(Edition::Later, 1, square), drawn(Edition::Later, 1, flush));
    let white = drawn(Edition::Xws, 1, square);
    assert!(white.concat().contains('_'));
    assert_eq!(white.concat().replace('_', "."), drawn(Edition::Later, 1, flush).concat());
    assert_eq!(drawn(Edition::Xws, 0, flush), drawn(Edition::Xws, 1, flush));
    assert!(!drawn(Edition::Later, 0, flush).concat().contains('#'));
}

#[test]
fn the_white_of_a_gray_lets_what_is_below_it_through_in_the_first_globalviews_but_no_other_ground_does() {
    let inside = |edition, pattern, ground| {
        let fill = shape::Fill { pattern: [pattern; 4], color: 1, gray: false, ground: Some(ground), shade: 2, textures: [false; 5] };
        let area = stroke::Area { x: 0, y: 0, width: 4, height: 2 };
        sketched_with(text::Form::Words, edition, shape::Shape::Rectangle { area, width: 1, line: None, fill: Some(fill) })[1][1..5].to_owned()
    };
    assert_eq!([Edition::Later, Edition::Windows1, Edition::X1].map(|edition| inside(edition, 0xAAAA, 0)), ["#_#_", "#.#.", "#.#."]);
    assert_eq!([Edition::Later, Edition::Windows1, Edition::X1].map(|edition| inside(edition, 0xAAAA, 1)), ["####"; 3]);
    assert_eq!([Edition::Later, Edition::Windows1, Edition::X1].map(|edition| inside(edition, 0, 0)), ["____"; 3]);
}

#[test]
fn a_document_tells_which_globalview_stored_it() {
    let edition = |software, looks| stored_by(software, Some(looks)).edition();
    assert_eq!([4, 5, 6, 7, 8, 9].map(|software| edition(software, 0x40)), [Edition::Xws, Edition::Xws, Edition::Windows1, Edition::X1, Edition::Later, Edition::Later]);
    // The Japanese GVWin 2.3 has the same number.
    assert_eq!(edition(6, 0), Edition::Later);
    assert_eq!(Beside::default().edition(), Edition::Later);
}

#[test]
fn an_ellipse_a_pixel_wide_is_a_rectangle_in_viewpoint_and_nothing_elsewhere() {
    let ellipse = shape::Shape::Ellipse { area: stroke::Area { x: 0, y: 0, width: 1, height: 2 }, width: 1, line: Some(THIN), fill: None };
    assert_eq!(sketched(text::Form::Short, ellipse)[..5], ["............", ".##.........", ".##.........", ".##.........", "............"]);
    assert!(!sketched(text::Form::Words, ellipse).concat().contains('#'));
}

#[test]
fn a_dashed_line_too_short_for_a_gap_is_whole_and_a_pixel_longer_in_viewpoint() {
    let line = shape::Line { pattern: stroke::Pattern::Dashed, width: 2, ..THIN };
    let short = shape::Shape::Line { from: Point { x: 0, y: 2 }, to: Point { x: 5, y: 2 }, line, ends: [shape::End::Flush; 2] };
    assert_eq!([text::Form::Short, text::Form::Words].map(|form| sketched(form, short)[2].clone()), [".######.....", ".#####......"]);
}

#[test]
fn a_dotted_border_of_a_table_is_four_wide_in_viewpoint() {
    let area = stroke::Area { x: 10, y: 10, width: 40, height: 20 };
    let border = frame::Border { stroke: stroke::Stroke { width: 1, pattern: stroke::Pattern::Solid, color: 1 }, edge: frame::Edge::DottedTable, inside: frame::Inside::Frame, area, whole: area };
    let top = |form| border.areas(form).into_iter().filter(|area| area.width > area.height).map(|area| area.height).max();
    assert_eq!((top(text::Form::Short), top(text::Form::Words)), (Some(4), Some(1)));
}

#[test]
fn a_double_border_of_an_odd_width_is_closed_at_all_outer_corners() {
    let double = stroke::Stroke { width: 3, pattern: stroke::Pattern::Double, color: 1 };
    let parts = double.around(stroke::Area { x: 10, y: 10, width: 40, height: 20 }, text::Form::Words);
    let covers = |x: i32, y: i32| parts.iter().any(|a| (a.x..a.x + a.width).contains(&x) && (a.y..a.y + a.height).contains(&y));
    let [left, above] = [6, 6];
    let [right, below] = [left + 48, above + 28];
    assert!((left..=right).all(|x| covers(x, above) && covers(x, below)) && (above..=below).all(|y| covers(left, y) && covers(right, y)));
    assert!(!covers(left - 1, above) && !covers(right + 1, above) && !covers(left, below + 1));
}

#[test]
fn the_dashes_around_a_table_all_count_from_above_or_the_left_and_around_a_frame_they_turn() {
    let dashed = stroke::Stroke { width: 3, pattern: stroke::Pattern::Dashed, color: 1 };
    let area = stroke::Area { x: 10, y: 10, width: 61, height: 42 };
    let sides = |parts: Vec<stroke::Area>| {
        let down = |at: i32| parts.iter().filter(|a| a.x == at - 1 && a.width == 3).map(|a| (a.y, a.height)).collect::<Vec<_>>();
        [down(area.x), down(area.x + area.width)]
    };
    let [left, right] = sides(dashed.around_table(area, text::Form::Words));
    assert_eq!((left.len(), left), (right.len(), right));
    let [left, right] = sides(dashed.around(area, text::Form::Words));
    assert_ne!(left, right);
}

#[test]
fn a_thin_dotted_border_of_a_table_clears_its_whole_line_and_a_wider_one_nothing() {
    let area = stroke::Area { x: 10, y: 10, width: 40, height: 20 };
    let border = |width| frame::Border { stroke: Stroke { width, pattern: Pattern::Dotted, color: 1 }, edge: frame::Edge::TableFrame, inside: frame::Inside::Frame, area, whole: area };
    let lines = border(1).grounds(text::Form::Words).into_iter().map(|a| (a.width, a.height)).collect::<Vec<_>>();
    assert_eq!(lines, [(40, 1), (40, 1), (1, 20), (1, 20)]);
    assert!(border(2).grounds(text::Form::Words).is_empty());
}

#[test]
fn the_screen_has_the_lines_below_rows_over_those_between_columns_and_paper_the_other_way() {
    let area = stroke::Area { x: 0, y: 0, width: 9, height: 9 };
    let line = |direction, shows_last| {
        let stroke = Stroke { width: 1, pattern: Pattern::Solid, color: 1 };
        (place::Item::Rule(frame::Rule { stroke, x: 0, y: 0, direction, len: 9, from: (0, 0), framed: None, ground: None, shows_last }), area)
    };
    let [row, column] = [line(stroke::Direction::Across, true), line(stroke::Direction::Down, false)];
    let directions = |items: Vec<(place::Item, stroke::Area)>| items.into_iter().map(|(item, _)| match item {
        place::Item::Rule(rule) => Some(rule.direction),
        _ => None,
    }).collect::<Vec<_>>();
    let edge = (place::Item::White(area), area);
    let shown = place::as_shown(vec![row.clone(), column.clone(), edge, row, column]);
    assert_eq!(directions(shown), [Some(stroke::Direction::Down), Some(stroke::Direction::Across), None, Some(stroke::Direction::Down), Some(stroke::Direction::Across)]);
}

#[test]
fn a_text_of_an_equation_hides_what_the_equation_has_shown_below_it() {
    let rows = |lower| {
        let mut resources = Resources::default();
        resources.fonts.add(&made::pictures(1, 10, 352)).unwrap();
        let picture = opened(&made::equation_over_itself(lower)).draw(0, &resources, View::Printed).unwrap();
        picture.pixels.chunks(picture.size.width as usize).filter(|row| row.contains(&text::BLACK)).count()
    };
    // The line between them is hidden too.
    assert_eq!([105, 353].map(rows), [1, 3]);
}
