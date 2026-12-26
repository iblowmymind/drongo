//! Drawn shapes as they are printed.
use super::super::shape::{End, Fill, Line, Mark, Point, Shape};
use super::super::stroke::{Area, Pattern, BLACK};
use super::super::trace::Slice;
use super::conic::{arc, wide, Curve, Ellipse};
use super::figure::{Grid, Pen, Window};
use super::press::{Between, Dots, Ends, Press, Tile};

type Place = (i32, i32);

impl Fill {
    /// The dots that are printed for it, if any.
    fn dots(&self) -> Option<Dots> {
        const GRAYS: [Dots; 4] = [
            [0; 16],
            [0x0202, 0x0707, 0x0707, 0x0202, 0x2020, 0x7070, 0x7070, 0x2020, 0x0202, 0x0707, 0x0707, 0x0202, 0x2020, 0x7070, 0x7070, 0x2020],
            [0x0F0F, 0x0F0F, 0x0F0F, 0x0F0F, 0xF0F0, 0xF0F0, 0xF0F0, 0xF0F0, 0x0F0F, 0x0F0F, 0x0F0F, 0x0F0F, 0xF0F0, 0xF0F0, 0xF0F0, 0xF0F0],
            [0xDFDF, 0x8F8F, 0x8F8F, 0xDFDF, 0xFDFD, 0xF8F8, 0xF8F8, 0xFDFD, 0xDFDF, 0x8F8F, 0x8F8F, 0xDFDF, 0xFDFD, 0xF8F8, 0xF8F8, 0xFDFD],
        ];
        /// Lines up, across, down and up to the right, and dots.
        const TEXTURES: [Dots; 5] = [
            [0x000F; 16],
            [0, 0, 0, 0, 0xFFFF, 0xFFFF, 0xFFFF, 0xFFFF, 0, 0, 0, 0, 0, 0, 0, 0],
            [0xE001, 0xF000, 0x7800, 0x3C00, 0x1E00, 0x0F00, 0x0780, 0x03C0, 0x01E0, 0x00F0, 0x0078, 0x003C, 0x001E, 0x000F, 0x8007, 0xC003],
            [0x003C, 0x0078, 0x00F0, 0x01E0, 0x03C0, 0x0780, 0x0F00, 0x1E00, 0x3C00, 0x7800, 0xF000, 0xE001, 0xC003, 0x8007, 0x000F, 0x001E],
            [0, 0, 0, 0, 0, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF],
        ];
        if self.shade == 0 && self.textures == [false; 5] {
            return None;
        }
        let mut dots = GRAYS[usize::from(self.shade)];
        for (_, texture) in self.textures.iter().zip(TEXTURES).filter(|(on, _)| **on) {
            for (row, more) in dots.iter_mut().zip(texture) {
                *row |= more;
            }
        }
        Some(dots)
    }
}

/// What an outline is filled with.
#[derive(Clone, Copy)]
pub(super) struct Paint {
    pub ground: Option<u16>,
    pub tile: Option<Tile>,
}

impl Paint {
    /// Where there are colors, one pattern has the ground's between its dots.
    fn new(fill: Option<Fill>, press: &Press) -> Option<Paint> {
        fill.map(|fill| {
            let dots = fill.dots();
            match dots.zip(fill.ground).and_then(|(dots, ground)| Some((dots, press.colored([ground, fill.color])?))) {
                Some(tile) => Paint { ground: None, tile: Some(tile) },
                None => Paint { ground: fill.ground, tile: dots.map(|dots| (dots, Between::Clear)) },
            }
        })
    }
}

/// What ViewPoint fills a shape with.
#[derive(Clone, Copy)]
enum Inside {
    Nothing,
    Black,
    Dots(Dots),
}

impl Inside {
    fn of(fill: Option<Fill>) -> Inside {
        match fill {
            Some(Fill { ground: Some(_), .. }) => Inside::Black,
            fill => fill.and_then(|fill| fill.dots()).map_or(Inside::Nothing, Inside::Dots),
        }
    }
}

fn pen(grid: Grid, line: Line, clip: Area) -> Pen {
    let width = if line.pattern == Pattern::Double { line.width / 3 } else { line.width };
    Pen::new(grid, width, line.pattern, line.color, clip)
}

impl Shape {
    /// The area its points span.
    fn area(&self) -> Area {
        let span = |points: &[Point]| {
            let range = |v: fn(&Point) -> i32| (points.iter().map(v).min().unwrap_or(0), points.iter().map(v).max().unwrap_or(0));
            let ((left, right), (top, bottom)) = (range(|p| p.x), range(|p| p.y));
            Area { x: left, y: top, width: right - left, height: bottom - top }
        };
        let around = |Point { x, y }: Point, far: i32| Area { x: x - far, y: y - far, width: 2 * far, height: 2 * far };
        match *self {
            Shape::Line { from, to, .. } => span(&[from, to]),
            Shape::Curve { from, control, to, .. } => span(&[from, control, to]),
            Shape::Rectangle { area, .. } | Shape::Ellipse { area, .. } => area,
            Shape::Triangle { corners, .. } => span(&corners),
            Shape::Slice { center, radius, .. } => around(center, radius),
            Shape::Mark { at, size, .. } => around(at, size / 2),
        }
    }
}

impl Press {
    pub fn shape(&mut self, shape: &Shape, (x, y): Place, clip: Area) {
        let on = |p: Point| Point { x: p.x + x, y: p.y + y };
        let area = shape.area();
        if (Area { x: area.x + x, y: area.y + y, ..area }).misses(clip) {
            return;
        }
        match *shape {
            Shape::Line { from, to, line, ends } => pen(self.grid(), line, clip).alone(self, on(from), on(to), ends),
            Shape::Rectangle { area, width, line, fill } => {
                let area = Area { x: area.x + x, y: area.y + y, ..area };
                if self.is_viewpoint() {
                    return self.box_with_fill(area, width, line, Inside::of(fill), clip);
                }
                let paint = Paint::new(fill, self);
                self.apart(|press| {
                    press.painted(area, clip, paint);
                    if let Some(line) = line {
                        press.rectangle_line(area, line, clip);
                    }
                });
            }
            Shape::Triangle { corners, width, line, fill } => {
                if self.is_viewpoint() {
                    return self.triangle_with_fill(corners.map(on), width, line, Inside::of(fill), clip);
                }
                let paint = Paint::new(fill, self);
                self.apart(|press| press.triangle(corners.map(on), clip, line, paint));
            }
            Shape::Mark { at, size, mark, hollow, color } => {
                // Without colors it is black, not as dark as its color.
                let color = if self.has_colors() { color } else { BLACK };
                self.apart(|press| press.mark(on(at), size, mark, hollow, color, clip));
            }
            Shape::Ellipse { area, width, line, fill } => {
                let ellipse = Ellipse { area: Area { x: area.x + x, y: area.y + y, ..area }, width, line };
                // Of a gray no white is printed under the dots.
                let fill = fill.map(|fill| Fill { ground: fill.ground.filter(|_| !fill.gray), ..fill });
                self.ellipse(ellipse, clip, Paint::new(fill, self));
            }
            Shape::Curve { from, control, to, sharpness, line, ends } => {
                let curve = Curve { offset: (x, y), points: [from, control, to], sharpness, line, ends };
                self.curve(&curve, clip);
            }
            Shape::Slice { center, from, middle, to, radius, line, fill } => {
                let inside = Inside::of(fill);
                let slice = Slice { center, from, middle, to, radius, line, fill };
                let paint = Paint::new(fill, self).filter(|paint| paint.ground.is_some() || paint.tile.is_some());
                self.slice(&slice, (x, y), paint, inside);
            }
        }
    }

    /// A slice of a pie. It is not cut by its frame.
    fn slice(&mut self, slice: &Slice, offset: Place, paint: Option<Paint>, inside: Inside) {
        let grid = self.grid();
        let place = |p: Point| grid.place((p.x + offset.0, p.y + offset.1));
        let fine = |(x, y): Place| (x * 300 / 2540, y * 300 / 2540);
        let middle = place(slice.center);
        let center = fine(middle);
        let around = |press: &mut Press, from: Place, to: Place| {
            let toward = (middle.1 - from.1 + from.0, from.0 - middle.0 + from.1);
            arc(fine(from), fine(toward), fine(to)).into_iter().for_each(|at| press.line_to(at));
        };
        let parts = slice.parts();
        let outline = |press: &mut Press| {
            press.ends(Ends::Round);
            let Some(line) = slice.line else { return };
            press.width(wide(line.width));
            press.move_to(center);
            press.line_to(fine(place(slice.from)));
            if slice.from != slice.to {
                for (n, ends) in parts.windows(2).enumerate() {
                    if n > 0 {
                        press.stroke();
                        press.move_to(fine(place(ends[0])));
                    }
                    around(press, place(ends[0]), place(ends[1]));
                }
                press.line_to(center);
            }
            press.stroke();
        };
        self.width(self.grid().micas(slice.line.map_or(0, |line| line.width)));
        self.aside(|press| {
            if press.is_viewpoint() {
                press.fine();
                outline(press);
                press.coarse();
                press.fill_with(inside);
            } else if let Some(paint) = paint {
                press.prepare(paint);
            }
            press.fine();
            if let Some(paint) = paint.filter(|_| slice.from != slice.to) {
                // The places halfway to the middle one are a little farther off
                // in a filled slice than in its line.
                let far = |p: Point| ((p.x + offset.0) * 882 / 25, (p.y + offset.1) * 882 / 25);
                let halfway = |n: usize| !press.is_viewpoint() && parts.len() == 5 && n % 2 == 1;
                let parts: Vec<_> = parts.iter().enumerate().map(|(n, &p)| if halfway(n) { far(p) } else { place(p) }).collect();
                for (n, ends) in parts.windows(2).enumerate() {
                    if let Paint { ground: Some(ground), tile: Some(_) } = paint {
                        if n > 0 {
                            press.paint(ground);
                        }
                    }
                    press.move_to(center);
                    press.line_to(fine(ends[0]));
                    around(press, ends[0], ends[1]);
                    press.line_to(center);
                    press.outline(1);
                    press.fill_outline(paint);
                }
                press.black();
            }
            if let Some(line) = slice.line {
                press.ink(line.color);
            }
            if !press.is_viewpoint() {
                outline(press);
            }
        });
    }

    fn mark(&mut self, Point { x, y }: Point, size: i32, mark: Mark, hollow: bool, color: u16, clip: Area) {
        let paint = Some(Paint { ground: (!hollow).then_some(color), tile: None });
        let line = Line { width: 1, pattern: Pattern::Solid, color };
        let inside = if hollow { Inside::Nothing } else { Inside::Black };
        let less = size - 1;
        let (left, top) = (x - less / 2, y - less / 2);
        match mark {
            Mark::Round if !hollow => {
                let pen = Pen::new(self.grid(), size, Pattern::Solid, color, clip);
                self.ink(color);
                self.width(pen.width);
                self.ends(Ends::Round);
                pen.dot(self, self.grid().place((x, y)));
            }
            Mark::Round => {
                let area = Area { x: left, y: top, width: less, height: less };
                self.ellipse(Ellipse { area, width: line.width, line: Some(line) }, clip, None);
            }
            Mark::Square => {
                let area = Area { x: left, y: top, width: less, height: less };
                if self.is_viewpoint() {
                    return self.box_with_fill(area, line.width, Some(line), inside, clip);
                }
                self.apart(|press| {
                    press.painted(area, clip, paint);
                    press.rectangle_line(area, line, clip);
                });
            }
            Mark::Triangle => {
                let corners = [Point { x: left + less / 2, y: top }, Point { x: left, y: top + less }, Point { x: left + less, y: top + less }];
                if self.is_viewpoint() {
                    return self.triangle_with_fill(corners, line.width, Some(line), inside, clip);
                }
                self.apart(|press| press.triangle(corners, clip, Some(line), paint));
            }
            Mark::Cross => {
                let pen = Pen::new(self.grid(), 1, Pattern::Solid, color, clip);
                for (from, to) in [((left, top), (left + less, top + less)), ((left, top + less), (left + less, top))] {
                    pen.alone(self, Point { x: from.0, y: from.1 }, Point { x: to.0, y: to.1 }, [End::Round; 2]);
                }
            }
        }
    }

    /// Fills an area with a color, then with the dots over it.
    fn painted(&mut self, area: Area, clip: Area, paint: Option<Paint>) {
        let Some((first, last)) = Pen::new(self.grid(), 1, Pattern::Solid, BLACK, clip).window.part(Window::new(self.grid(), area)) else { return };
        let Paint { ground, tile } = paint.unwrap_or(Paint { ground: None, tile: None });
        if let Some(ground) = ground {
            self.paint(ground);
            self.rectangle(first, last);
        }
        if let Some(tile) = tile {
            self.pattern(tile);
            self.rectangle(first, last);
        }
        self.black();
    }

    /// ViewPoint draws the line first.
    fn box_with_fill(&mut self, area: Area, width: i32, line: Option<Line>, fill: Inside, clip: Area) {
        match line {
            Some(line) => self.rectangle_line(area, line, clip),
            None => self.width(Pen::new(self.grid(), width, Pattern::Solid, BLACK, clip).width),
        }
        let inside = Window::new(self.grid(), clip).part(Window::new(self.grid(), area));
        self.fill_after(fill, |press| {
            if let Some((first, last)) = inside {
                press.rectangle(first, last);
            }
        });
    }

    fn triangle_with_fill(&mut self, corners: [Point; 3], width: i32, line: Option<Line>, fill: Inside, clip: Area) {
        let grid = self.grid();
        let corners = corners.map(|p| grid.place((p.x, p.y)));
        match line {
            Some(line) => self.triangle_line(corners, line, clip),
            None => self.width(Pen::new(grid, width, Pattern::Solid, BLACK, clip).width),
        }
        let half = Pen::new(grid, width, Pattern::Solid, BLACK, clip).width / 2;
        let Some(outline) = cut(corners, Window::new(grid, clip), half) else { return };
        self.fill_after(fill, |press| {
            press.move_to(outline[0]);
            outline[1..].iter().for_each(|&corner| press.line_to(corner));
            press.outline(1);
            press.fill();
        });
    }

    /// Fills a shape as ViewPoint does, and sets black after it.
    fn fill_after(&mut self, inside: Inside, shape: impl FnOnce(&mut Press)) {
        self.fill_with(inside);
        match inside {
            Inside::Nothing => {}
            Inside::Black => shape(self),
            Inside::Dots(_) => {
                shape(self);
                self.gray((1, 1));
            }
        }
    }

    fn fill_with(&mut self, inside: Inside) {
        match inside {
            Inside::Nothing => {}
            Inside::Black => self.gray((1, 1)),
            Inside::Dots(dots) => self.dots(dots),
        }
    }

    fn rectangle_line(&mut self, area: Area, line: Line, clip: Area) {
        self.around(area, pen(self.grid(), line, clip));
    }

    fn triangle(&mut self, corners: [Point; 3], clip: Area, line: Option<Line>, paint: Option<Paint>) {
        let grid = self.grid();
        let [a, b, c] = corners.map(|p| grid.place((p.x, p.y)));
        let half = grid.micas(line.map_or(1, |line| line.width.min(6))) / 2;
        let Some(outline) = cut([a, b, c], Window::new(grid, clip), half) else { return };
        if let Some(paint) = paint.filter(|p| p.ground.is_some() || p.tile.is_some()) {
            self.prepare(paint);
            self.move_to(outline[0]);
            outline[1..].iter().for_each(|&corner| self.line_to(corner));
            self.outline(1);
            self.finish_fill(paint);
        }
        if let Some(line) = line {
            self.triangle_line([a, b, c], line, clip);
        }
    }

    fn triangle_line(&mut self, [a, b, c]: [Place; 3], line: Line, clip: Area) {
        let pen = pen(self.grid(), line, clip);
        self.ink(line.color);
        self.width(pen.width);
        self.ends(Ends::Round);
        let sides = [(a, b), (b, c), (c, a)];
        if line.pattern == Pattern::Solid {
            sides.into_iter().for_each(|(from, to)| pen.segment(self, from, to));
        } else {
            [a, b, c].into_iter().for_each(|at| pen.dot(self, at));
            self.ends(Ends::Flat);
            sides.into_iter().for_each(|(from, to)| pen.line(self, from, to));
        }
    }

    /// Sets the color an outline is filled with first.
    pub fn prepare(&mut self, paint: Paint) {
        if let Some(tile) = paint.tile {
            self.pattern(tile);
        }
        if let Some(ground) = paint.ground {
            self.paint(ground);
        }
    }

    /// Fills the outline made last.
    fn finish_fill(&mut self, paint: Paint) {
        self.fill_outline(paint);
        self.black();
    }

    fn fill_outline(&mut self, paint: Paint) {
        match paint {
            Paint { ground: Some(_), tile: Some(tile) } => {
                self.twice();
                self.fill();
                self.pattern(tile);
                self.fill();
            }
            _ => self.fill(),
        }
    }
}

/// The corners of the part of a triangle in a window, as GVWin finds them,
/// which knows one corner of the window at most. One nearer than `half` to its
/// edge is taken for outside. Of a triangle that is all outside there is
/// something only if two of its sides are in the window.
fn cut(corners: [Place; 3], window: Window, half: i32) -> Option<Vec<Place>> {
    let [a, b, c] = corners;
    let out = corners.map(|corner| !window.holds(corner, half));
    let mut cuts = Vec::new();
    for (i, j) in [(0, 1), (1, 2), (2, 0)] {
        if let Some((from, to)) = window.cut(corners[i], corners[j]) {
            cuts.extend([(out[i], from), (out[j], to)].into_iter().filter_map(|(out, end)| out.then_some(end)));
        }
    }
    // The corner of the window between two cuts, away from what is inside.
    let between = |p: Place, q: Place, inside: Place| {
        let side = |at: Place| (i64::from(q.0 - p.0) * i64::from(at.1 - p.1) - i64::from(q.1 - p.1) * i64::from(at.0 - p.0)).signum();
        let corner = if side((p.0, q.1)) == side(inside) { (q.0, p.1) } else { (p.0, q.1) };
        (p.0 != q.0 && p.1 != q.1).then_some(corner)
    };
    let around = |parts: &[Option<Place>]| parts.iter().flatten().copied().collect();
    Some(match (out, cuts.as_slice()) {
        ([false, false, false], _) => vec![a, b, c],
        ([true, false, false], &[p, q]) => around(&[Some(p), Some(b), Some(c), Some(q), between(p, q, b)]),
        ([false, true, false], &[p, q]) => around(&[Some(a), Some(p), between(p, q, c), Some(q), Some(c)]),
        ([false, false, true], &[p, q]) => around(&[Some(a), Some(b), Some(p), between(p, q, a), Some(q)]),
        ([false, true, true], &[p, q]) => around(&[Some(a), Some(p), between(p, q, a), Some(q)]),
        ([true, false, true], &[p, q]) => around(&[Some(b), Some(p), between(p, q, b), Some(q)]),
        ([true, true, false], &[p, q]) => around(&[Some(c), Some(p), between(p, q, c), Some(q)]),
        ([false, true, true], &[p, q, r, s]) => vec![a, p, q, r, s],
        ([true, false, true], &[p, q, r, s]) => vec![p, b, q, r, s],
        ([true, true, false], &[p, q, r, s]) => vec![p, q, r, c, s],
        ([true, true, true], [_, _, _, _] | [_, _, _, _, _, _]) => cuts,
        _ => return None,
    })
}
