//! Equations on paper. Their symbols and lines are placed in micas, their
//! texts at whole points as every other text.
use super::super::equation::{Mark, Measure, Piece, Symbol, Unit};
use super::super::layout::Layout;
use super::super::shape::Point;
use super::super::{Document, Result};
use super::conic::arc;
use super::figure::Grid;
use super::press::{Ends, Press};
use super::printed;

/// The next whole point for a place in micas.
fn point(micas: i32) -> i32 {
    -(-i64::from(micas) * 1000).div_euclid(35_277) as i32
}


impl Document {
    pub(super) fn print_equation(&self, press: &mut Press, layout: &Layout<'_>, number: u16, mut corner: Point) -> Result<()> {
        if press.is_star() {
            // Printed it is as far from the edges as a frame's text, which
            // it is not on the screen.
            corner = Point { x: corner.x + 4, y: corner.y + 4 };
        }
        for piece in self.equations.pieces(number, corner, Unit::Micas, layout.fonts()) {
            match piece {
                Piece::Text(node, at) => {
                    // What is not there leaves its place empty.
                    if let Ok(block) = self.equation_text(layout, node, Point { x: point(at.x), y: point(at.y) }) {
                        press.text(&block, layout)?;
                    }
                }
                Piece::Empty(_) => {}
                Piece::Symbol(symbol, at) => press.symbol(&symbol, at),
                Piece::Over(area) => {
                    let y = area.y + area.height / 2;
                    press.rule(area.height, Ends::Round, [(area.x, y), (area.x + area.width - 1, y)]);
                }
                Piece::Letter { face, code, at, .. } => {
                    press.look((face, 0), 0);
                    let (x, y) = press.older(at.x, at.y);
                    press.place(x, y);
                    press.character(printed(code));
                    press.show();
                }
                Piece::Bar(area) if press.is_star() => {
                    let micas = |points: i32| points * 3528 / 100;
                    press.area_of((micas(area.x), micas(area.y)), (micas(area.width), micas(area.height)));
                }
                Piece::Bar(area) => press.area_of(press.older(area.x, area.y), (Grid::POINTS.micas(area.width), Grid::POINTS.micas(area.height))),
                Piece::Slash { area, thick } => {
                    press.width(thick);
                    press.ends(Ends::Round);
                    press.move_to((area.x, area.y + area.height - 1));
                    press.line_to((area.x + area.width - 1, area.y));
                    press.stroke();
                }
            }
        }
        Ok(())
    }
}

impl Press {
    /// The place for a pixel of an older equation: for its middle, or on Star
    /// for its corner.
    fn older(&self, x: i32, y: i32) -> (i32, i32) {
        let middle = |pixel: i32| ((i64::from(pixel) * 2540 + 1270) / 72) as i32;
        if self.is_star() { (self.micas(x), self.micas(y)) } else { (middle(x), middle(y)) }
    }

    /// A black line across or down.
    fn rule(&mut self, thick: i32, ends: Ends, [from, to]: [(i32, i32); 2]) {
        self.width(thick);
        self.ends(ends);
        self.move_to(from);
        self.blacken();
        self.line_to(to);
        self.stroke();
    }

    fn symbol(&mut self, symbol: &Measure, at: Point) {
        match symbol.symbol {
            Symbol::Across => {
                let y = at.y + symbol.down / 2;
                return self.rule(symbol.down, Ends::Square, [(at.x, y), (at.x + symbol.across - 1, y)]);
            }
            Symbol::Down => {
                let x = at.x + symbol.across / 2;
                return self.rule(symbol.across, Ends::Square, [(x, at.y), (x, at.y + symbol.down - 1)]);
            }
            Symbol::Integral(_) | Symbol::Product | Symbol::Sum | Symbol::Root | Symbol::Upright(_) | Symbol::Lying(_) => {}
        }
        self.look((symbol.face, 0), 0);
        for (code, right, down) in symbol.printed() {
            self.place(at.x + right, at.y + down);
            self.character(code);
        }
        self.show();
        let Some((mark, across)) = symbol.printed_mark() else { return };
        const THIN: i32 = 35;
        /// How far right of an integral's corner its middle is.
        const MIDDLE: i32 = 200;
        let (x, y) = (at.x + MIDDLE, at.y + symbol.down / 2);
        self.width(THIN);
        match mark {
            Mark::None => return,
            Mark::Ring => {
                // Two halves, each drawn towards a point far beside it.
                const FAR: i32 = 9;
                let (above, below) = ((x, y - across / 2), (x, y + across / 2));
                self.move_to(above);
                // The second begins where the first was drawn to.
                let mut from = above;
                for (toward, to) in [(x + FAR * across, below), (x - FAR * across, above)] {
                    for at in arc(from, (toward, y), to) {
                        self.line_to(at);
                        from = at;
                    }
                }
            }
            Mark::Slash => {
                let [right, up] = [0.866, 0.5].map(|way: f32| ((way * across as f32).round() as i32 + 1) / 2);
                self.move_to((x - right, y + up));
                self.line_to((x + right, y - up));
            }
        }
        self.stroke();
    }
}
