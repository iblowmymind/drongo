//! What is drawn on a page besides its text: frames, tables and shapes.
use super::super::frame::{Border, Edge, Inside, Rule};
use super::super::shape::{End, Head, Point};
use super::super::stroke::{Area, Direction, Pattern};
use super::dashes::Dashes;
use super::press::{Dots, Ends, Press};

type Place = (i32, i32);

/// Micas for whole points, as places of figures count them. A place far off
/// every page is brought nearer.
pub(in super::super) fn micas(points: i32) -> i32 {
    const FAR: i32 = 1 << 21;
    points.clamp(-FAR, FAR) * 635 / 18
}

fn place((x, y): Place) -> Place {
    (micas(x), micas(y))
}

/// The part of a page a figure is drawn in, by its corners in micas.
#[derive(Clone, Copy)]
pub(super) struct Window {
    pub first: Place,
    pub last: Place,
}

impl Window {
    pub fn new(Area { x, y, width, height }: Area) -> Window {
        Window { first: place((x, y)), last: place((x + width, y + height)) }
    }

    /// Whether a place is at least so far inside.
    pub fn holds(&self, (x, y): Place, inside: i32) -> bool {
        (self.first.0 + inside..=self.last.0 - inside).contains(&x) && (self.first.1 + inside..=self.last.1 - inside).contains(&y)
    }

    /// The corners of the part of an area that is inside.
    pub fn part(&self, area: Area) -> Option<(Place, Place)> {
        let first = self.nearest(place((area.x, area.y)));
        let last = self.nearest(place((area.x + area.width, area.y + area.height)));
        (first.0 != last.0 && first.1 != last.1).then_some((first, last))
    }

    /// The part of a line that is inside.
    pub fn cut(&self, from: Place, to: Place) -> Option<(Place, Place)> {
        let turn = |(x, y): Place| (y, x);
        let across = ordered(from, to, |from, to| between(from, to, self.first.0, self.last.0));
        let within = across.and_then(|(from, to)| ordered(turn(from), turn(to), |from, to| between(from, to, self.first.1, self.last.1)));
        within.map(|(from, to)| (turn(from), turn(to)))
    }

    fn nearest(&self, (x, y): Place) -> Place {
        (x.max(self.first.0).min(self.last.0), y.max(self.first.1).min(self.last.1))
    }
}

/// The part of a line between two places along one axis.
fn between(from: Place, to: Place, first: i32, last: i32) -> Option<(Place, Place)> {
    if to.0 < first || last < from.0 {
        return None;
    }
    let at = |x: i32| (x, (i64::from(to.1 - from.1) * i64::from(x - from.0) / i64::from(to.0 - from.0)) as i32 + from.1);
    Some((if from.0 < first { at(first) } else { from }, if to.0 > last { at(last) } else { to }))
}

/// Both ends of a line swapped, or not, so that the first is before the last.
fn ordered(from: Place, to: Place, cut: impl Fn(Place, Place) -> Option<(Place, Place)>) -> Option<(Place, Place)> {
    if from.0 < to.0 {
        cut(from, to)
    } else {
        cut(to, from).map(|(to, from)| (from, to))
    }
}

/// How a figure's line is drawn: its width in micas, and where it may go.
#[derive(Clone, Copy)]
pub(super) struct Pen {
    pub pattern: Pattern,
    color: u16,
    pub width: i32,
    /// The width in points, of which the ends depend.
    points: i32,
    pub window: Window,
}

impl Pen {
    /// The widest line that prints is 6 points.
    pub fn new(width: i32, pattern: Pattern, color: u16, clip: Area) -> Pen {
        const WIDEST: i32 = 6;
        Pen { pattern, color, width: micas(width.min(WIDEST)), points: width, window: Window::new(clip) }
    }

    pub fn set(&self, press: &mut Press) {
        press.width(self.width);
        press.ink(self.color);
    }

    /// A straight line as far as it is in the window.
    pub fn segment(&self, press: &mut Press, from: Place, to: Place) {
        if let Some((from, to)) = self.window.cut(from, to) {
            press.move_to(from);
            press.line_to(to);
            press.stroke();
        }
    }

    /// A line in this pen's pattern.
    pub fn line(&self, press: &mut Press, from: Place, to: Place) {
        let (from, to) = if from.0 > to.0 { (to, from) } else { (from, to) };
        match self.pattern {
            Pattern::Solid => self.segment(press, from, to),
            Pattern::Double => {
                let (x, y) = along(from, to);
                let (x, y) = (-y * self.width / 64, x * self.width / 64);
                self.segment(press, (from.0 - x, from.1 - y), (to.0 - x, to.1 - y));
                self.segment(press, (from.0 + x, from.1 + y), (to.0 + x, to.1 + y));
            }
            Pattern::Dashed | Pattern::Dotted | Pattern::Broken => {
                let (x, y) = (to.0 - from.0, to.1 - from.1);
                let Some(dashes) = Dashes::new(self.pattern, length(x, y), self.width, false) else { return };
                let up = if y < 0 { -1 } else { 1 };
                for ((ax, bx), (ay, by)) in dashes.share(x).into_iter().zip(dashes.share(y.abs())) {
                    self.segment(press, (from.0 + ax, from.1 + up * ay), (from.0 + bx, from.1 + up * by));
                }
            }
        }
    }

    /// The same for a line that is no part of something else.
    pub fn alone(&self, press: &mut Press, from: Point, to: Point, ends: [End; 2]) {
        if press.is_x() && self.width != 0 {
            self.set(press);
            press.aside(|press| self.draw(press, from, to, ends));
        } else {
            self.draw(press, from, to, ends);
        }
    }

    /// A line between two points that has its ends. A double line too thin
    /// for three is not there.
    pub fn draw(&self, press: &mut Press, from: Point, to: Point, ends: [End; 2]) {
        if self.width == 0 {
            return;
        }
        let [mut from, mut to] = [from, to].map(|p| place((p.x, p.y)));
        self.set(press);
        if from == to {
            if ends.contains(&End::Round) {
                press.ends(Ends::Round);
                self.dot(press, from);
            }
            return;
        }
        if self.pattern == Pattern::Solid && ends == [End::Round; 2] {
            press.ends(Ends::Round);
            return self.segment(press, from, to);
        }
        let (x, y) = along(from, to);
        let (x, y) = (x * self.width / 64, y * self.width / 64);
        let (x, y) = if self.pattern == Pattern::Double { (x, y) } else { (x / 2, y / 2) };
        match ends[0] {
            // The workstation starts a double line too late instead.
            End::Square if self.pattern == Pattern::Double => from = (from.0 + x, from.1 + y),
            End::Square => from = (from.0 - x, from.1 - y),
            _ => from = self.end(press, ends[0], from, to),
        }
        match ends[1] {
            End::Square => to = (to.0 + x, to.1 + y),
            end if end == ends[0] && end == End::Round => self.dot(press, to),
            end => to = self.end(press, end, to, from),
        }
        press.ends(Ends::Flat);
        self.line(press, from, to);
    }
}

impl Pen {
    /// Draws a round end or an arrow head. The line goes to where it returns.
    fn end(&self, press: &mut Press, end: End, tip: Place, toward: Place) -> Place {
        match end {
            _ if self.pattern == Pattern::Double => tip,
            End::Round => {
                press.ends(Ends::Round);
                self.dot(press, tip);
                tip
            }
            End::Arrow(head) => self.head(press, head, tip, toward),
            End::Flush | End::Square => tip,
        }
    }

    /// A round dot, unless a part of it is outside the window.
    pub fn dot(&self, press: &mut Press, at: Place) {
        if self.window.holds(at, self.width / 2) {
            press.move_to(at);
            press.line_to(at);
            press.stroke();
        }
    }

    fn head(&self, press: &mut Press, head: Head, tip: Place, toward: Place) -> Place {
        let arrow = Arrow::new(head, self.points, tip, toward, |quarters| micas(quarters) / 4);
        arrow.draw(press, &self.window)
    }
}

/// An arrow head.
pub(super) struct Arrow {
    tip: Place,
    sides: [Place; 2],
    back: Place,
    /// How far the back is drawn in.
    notch: Option<Place>,
}

impl Arrow {
    /// Its measures are in quarters of a point, larger for wider lines.
    pub fn new(head: Head, width: i32, tip: Place, toward: Place, unit: impl Fn(i32) -> i32) -> Arrow {
        const FURTHER: [i32; 4] = [2, 4, 6, 8];
        const LENGTH: [[i32; 3]; 4] = [[16, 28, 35], [22, 40, 56], [26, 48, 70], [30, 56, 84]];
        const HALF: [[i32; 3]; 4] = [[16, 14, 10], [22, 20, 16], [26, 24, 20], [30, 28, 24]];
        const NOTCH: [i32; 4] = [25, 40, 50, 60];
        let size = match width {
            ..=1 => 0,
            2 => 1,
            3 => 2,
            _ => 3,
        };
        let look = match head {
            Head::Wide => 0,
            Head::Pointed => 1,
            Head::Notched => 2,
        };
        let (x, y) = along(tip, toward);
        let from = |(ax, ay): Place, quarters: i32| {
            let far = unit(quarters);
            (ax + x * far / 64, ay + y * far / 64)
        };
        let tip = from(tip, FURTHER[size]);
        let back = from(tip, LENGTH[size][look]);
        let half = unit(HALF[size][look]);
        let (across, down) = (-y * half / 64, x * half / 64);
        let sides = [(back.0 + across, back.1 + down), (back.0 - across, back.1 - down)];
        Arrow { tip, sides, back, notch: (head == Head::Notched).then(|| from(tip, NOTCH[size])) }
    }

    /// Draws it if all of it is in the window. The line goes to where it returns.
    pub fn draw(&self, press: &mut Press, window: &Window) -> Place {
        let Arrow { tip, sides, back, notch } = *self;
        if ![tip, sides[0], sides[1]].iter().all(|&at| window.holds(at, 0)) {
            return back;
        }
        press.move_to(tip);
        press.line_to(sides[0]);
        if let Some(notch) = notch {
            press.line_to(notch);
            press.move_to(tip);
            press.line_to(notch);
        }
        press.line_to(sides[1]);
        press.outline(if notch.is_some() { 2 } else { 1 });
        press.fill();
        notch.unwrap_or(back)
    }
}

/// How far a line goes across and down in 64 of its length.
pub(super) fn along(from: Place, to: Place) -> Place {
    let (x, y) = (to.0 - from.0, to.1 - from.1);
    match length(x, y) {
        0 => (0, 0),
        len => (x * 64 / len, y * 64 / len),
    }
}

/// A length, by steps that may end one off.
pub(super) fn length(x: i32, y: i32) -> i32 {
    const STEPS: usize = 11;
    let square = |v: i32| i64::from(v) * i64::from(v);
    let sum = square(x) + square(y);
    if sum < 4 {
        return i32::from(sum > 0);
    }
    let first = 1 << ((sum.ilog2()) / 2);
    (0..STEPS).fold(first, |root: i64, _| (root + sum / root) / 2) as i32
}

impl Press {
    /// Fills an area with a color, as far as it is in the window.
    fn area(&mut self, area: Area, clip: Area, color: u16) {
        if let Some((first, last)) = Window::new(clip).part(area) {
            self.paint(color);
            self.rectangle(first, last);
            self.black();
        }
    }

    /// Four lines around an area. The window cuts off none of their width.
    pub fn around(&mut self, area: Area, pen: Pen) {
        pen.set(self);
        let half = if pen.pattern == Pattern::Double { 3 * pen.width } else { pen.width } / 2;
        let Window { first, last } = pen.window;
        /// GlobalView for X lets half a line of one point at the left and the top
        /// be cut off, and stays as much farther from the right and the bottom.
        const HALF_POINT: i32 = 17;
        let (before, after) = if self.is_x() { (0, half + HALF_POINT) } else { (half, half) };
        let least = |at: i32, first: i32| if at >= first { at.max(first + before) } else { at };
        let most = |at: i32, last: i32| if at <= last { at.min(last - after) } else { at };
        let (left, top) = place((area.x, area.y));
        let (right, bottom) = place((area.x + area.width, area.y + area.height));
        let (left, top, right, bottom) = (least(left, first.0), least(top, first.1), most(right, last.0), most(bottom, last.1));
        self.ends(Ends::Flat);
        pen.line(self, (left - half, top), (right + half, top));
        pen.line(self, (right, top - half), (right, bottom + half));
        pen.line(self, (right + half, bottom), (left - half, bottom));
        pen.line(self, (left, bottom + half), (left, top - half));
    }

    pub fn background(&mut self, area: Area, border: Option<Border>, clip: Area, color: u16) {
        let area = border.filter(|b| b.inside == Inside::Text).map_or(area, |b| b.middle());
        self.area(area, clip, color);
    }

    /// Captions in graphics have a pattern without a dot behind them.
    pub fn caption(&mut self, Area { x, y, width, height }: Area) {
        const NONE: Dots = [0; 16];
        let [x, y, width, height] = [x, y, width, height].map(|points| points * 35_278 / 1000);
        self.dots(NONE);
        self.rectangle((x + width, y + height), (x, y));
        self.gray((1, 1));
    }

    pub fn border(&mut self, border: &Border, clip: Area) {
        let Border { stroke, area, whole, .. } = *border;
        if area.misses(clip) {
            return;
        }
        let clip = if border.inside == Inside::Text { clip.within(whole) } else { clip };
        match (border.edge, border.inside) {
            (Edge::Button, _) => self.button(border, clip),
            (Edge::Frame | Edge::TableFrame, inside) => {
                if !self.is_x() {
                    self.black();
                }
                let Area { x, y, width, height } = area;
                // The middle of the line, as near as whole points allow.
                let half = if inside == Inside::Text { border.thickness() / 2 } else { 0 };
                self.around(Area { x: x + half, y: y + half, width: width - 2 * half, height: height - 2 * half }, Pen::new(stroke.width, stroke.pattern, stroke.color, clip));
            }
            (edge @ (Edge::Table | Edge::DottedTable), _) => {
                /// As wide as the number that a dotted look has.
                const DOTTED: i32 = 4;
                let ((width, out), Area { x, y, .. }) = (if edge == Edge::Table { (stroke.width, 0) } else { (DOTTED, 1) }, area);
                let pen = Pen::new(width, stroke.pattern, stroke.color, Area { x: whole.x - out, y: whole.y - out, width: whole.width + 2 * out, height: whole.height + 2 * out });
                let Area { x, y, width, height } = Area { x: x - out, y: y - out, width: area.width + 3 * out, height: area.height + 3 * out };
                let [top, bottom] = [y, y + height].map(|y| [Point { x, y }, Point { x: x + width, y }]);
                let [right, left] = [x + width, x].map(|x| [Point { x, y }, Point { x, y: y + height }]);
                for [from, to] in [top, bottom, right, left] {
                    pen.alone(self, from, to, [End::Square; 2]);
                }
            }
        }
    }

    /// A button's border has its corners cut.
    fn button(&mut self, border: &Border, clip: Area) {
        const SHARE: i32 = 8;
        const SHORTEST: i32 = 4;
        let Area { x, y, width, height } = border.middle();
        let cut = (width.min(height) / SHARE).max(SHORTEST);
        let (right, bottom) = (x + width, y + height);
        let pen = Pen::new(border.stroke.width, border.stroke.pattern, border.stroke.color, clip);
        for [(ax, ay), (bx, by)] in [
            [(x + cut, y), (right - cut, y)],
            [(right - cut, y), (right, y + cut)],
            [(right, y + cut), (right, bottom - cut)],
            [(right - cut, bottom), (right, bottom - cut)],
            [(x + cut, bottom), (right - cut, bottom)],
            [(x, bottom - cut), (x + cut, bottom)],
            [(x, y + cut), (x, bottom - cut)],
            [(x, y + cut), (x + cut, y)],
        ] {
            pen.alone(self, Point { x: ax, y: ay }, Point { x: bx, y: by }, [End::Round; 2]);
        }
    }

    /// Draws a line of a table. One under headings without any height is left out.
    pub fn table_rule(&mut self, rule: &Rule, clip: Area) {
        if rule.direction == Direction::Across && rule.y == clip.y {
            return;
        }
        let (x, y) = rule.end();
        Pen::new(rule.stroke.width, rule.stroke.pattern, rule.stroke.color, rule.framed.unwrap_or(clip)).alone(self, Point { x: rule.x, y: rule.y }, Point { x, y }, [End::Flush; 2]);
    }
}
