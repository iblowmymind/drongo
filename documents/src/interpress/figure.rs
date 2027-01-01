//! What is drawn on a page besides its text: frames, tables and shapes.
use super::super::frame::{Border, Edge, Inside, Rule};
use super::super::shape::{End, Head, Point};
use super::super::stroke::{Area, Direction, Pattern, Stroke};
use super::dashes::Dashes;
use super::press::{Dots, Ends, Press};

type Place = (i32, i32);

/// How many micas a point has in places of figures: a ratio.
#[derive(Clone, Copy)]
pub(in super::super) struct Grid {
    pub above: i32,
    pub below: i32,
    /// What places are counted from, which counts by itself.
    pub from: Place,
}

impl Grid {
    pub const POINTS: Grid = Grid { above: 635, below: 18, from: (0, 0) };
    /// ViewPoint's points are a little larger.
    pub const LARGER: Grid = Grid { above: 882, below: 25, from: (0, 0) };

    /// Micas for whole points. A place far off every page is brought nearer.
    pub fn micas(self, points: i32) -> i32 {
        const FAR: i32 = 1 << 21;
        points.clamp(-FAR, FAR) * self.above / self.below
    }

    pub fn place(self, (x, y): Place) -> Place {
        let place = |at: i32, from: i32| self.micas(at - from) + self.micas(from);
        (place(x, self.from.0), place(y, self.from.1))
    }
}

/// The part of a page a figure is drawn in, by its corners in micas.
#[derive(Clone, Copy)]
pub(super) struct Window {
    pub first: Place,
    pub last: Place,
}

impl Window {
    pub fn new(grid: Grid, Area { x, y, width, height }: Area) -> Window {
        Window { first: grid.place((x, y)), last: grid.place((x + width, y + height)) }
    }

    /// Whether a place is at least so far inside.
    pub fn holds(&self, (x, y): Place, inside: i32) -> bool {
        (self.first.0 + inside..=self.last.0 - inside).contains(&x) && (self.first.1 + inside..=self.last.1 - inside).contains(&y)
    }

    /// The corners of the part of an area that is inside.
    pub fn part(&self, area: Window) -> Option<(Place, Place)> {
        let [first, last] = [area.first, area.last].map(|corner| self.nearest(corner));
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

/// The window of a table's lines on Star. Only the sheet's left and upper edges
/// cut off anything of them.
const SHEET: Area = Area { x: 0, y: 0, width: i16::MAX as i32, height: i16::MAX as i32 };

/// How a figure's line is drawn: its width in micas, and where it may go.
#[derive(Clone, Copy)]
pub(super) struct Pen {
    pub pattern: Pattern,
    color: u16,
    pub width: i32,
    /// The width in points, of which the ends depend.
    points: i32,
    pub window: Window,
    grid: Grid,
}

impl Pen {
    /// The widest line that prints is 6 points.
    pub fn new(grid: Grid, width: i32, pattern: Pattern, color: u16, clip: Area) -> Pen {
        const WIDEST: i32 = 6;
        Pen { pattern, color, width: grid.micas(width.min(WIDEST)), points: width, window: Window::new(grid, clip), grid }
    }

    pub fn set(&self, press: &mut Press) {
        press.width(self.width);
        press.ink(self.color);
    }

    /// A straight line as far as it is in the window.
    pub fn segment(&self, press: &mut Press, from: Place, to: Place) {
        if press.is_star() {
            return self.whole(press, from, to);
        }
        if let Some((from, to)) = self.window.cut(from, to) {
            press.move_to(from);
            press.line_to(to);
            press.stroke();
        }
    }

    /// A straight line on Star: a level or upright one with flat ends that goes
    /// out of the window is the part of its area in it, and any other is only
    /// there if both its ends are.
    fn whole(&self, press: &mut Press, from: Place, to: Place) {
        let half = self.width / 2;
        let upright = from.0 == to.0;
        if press.set.ends == Some(Ends::Flat) && (upright || from.1 == to.1) {
            let across = |a: i32, b: i32, flat: bool| if flat { (a - half, a - half + self.width) } else { (a.min(b), a.max(b)) };
            let (x, y) = (across(from.0, to.0, upright), across(from.1, to.1, !upright));
            let [first, last] = [self.window.first, self.window.last];
            let near = |(a, b): (i32, i32), low: i32, high: i32| (a.min(high).max(low), b.min(high).max(low));
            let (left, right) = near(x, first.0, last.0);
            let (top, bottom) = near(y, first.1, last.1);
            if ((left, right), (top, bottom)) != (x, y) {
                if left != right && top != bottom {
                    press.area_of((left, top), (right - left, bottom - top));
                }
                return;
            }
        } else if ![from, to].iter().all(|&end| self.window.holds(end, half)) {
            return;
        }
        press.move_to(from);
        press.line_to(to);
        press.stroke();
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
                for ((ax, bx), (ay, by)) in dashes.share(x, press.is_star()).into_iter().zip(dashes.share(y.abs(), press.is_star())) {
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
        let [mut from, mut to] = [from, to].map(|p| self.grid.place((p.x, p.y)));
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
            End::Round if ends[0] == End::Round && self.pattern != Pattern::Double => self.dot(press, to),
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
        let arrow = Arrow::new(head, self.points, tip, toward, |quarters| self.grid.micas(quarters) / 4);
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
        let part = Window::new(self.grid(), clip).part(Window::new(self.grid(), area));
        // ViewPoint sets the color even for nothing.
        if part.is_some() || self.is_viewpoint() {
            self.paint(color);
            if let Some((first, last)) = part {
                self.rectangle(first, last);
            }
            self.black();
        }
    }

    /// Four lines around an area. The window cuts off none of their width, but
    /// on ViewPoint.
    pub fn around(&mut self, area: Area, pen: Pen) {
        pen.set(self);
        let half = if pen.pattern == Pattern::Double { 3 * pen.width } else { pen.width } / 2;
        let Pen { window: Window { first, last }, grid, .. } = pen;
        /// GlobalView for X lets half a line of one point at the left and the top
        /// be cut off, and stays as much farther from the right and the bottom.
        const HALF_POINT: i32 = 17;
        let (before, after) = if self.is_viewpoint() {
            (0, 0)
        } else if self.is_x() {
            (0, half + HALF_POINT)
        } else {
            (half, half)
        };
        let least = |at: i32, first: i32| if at >= first { at.max(first + before) } else { at };
        let most = |at: i32, last: i32| if at <= last { at.min(last - after) } else { at };
        let (left, top) = grid.place((area.x, area.y));
        let (right, bottom) = grid.place((area.x + area.width, area.y + area.height));
        let (left, top, right, bottom) = (least(left, first.0), least(top, first.1), most(right, last.0), most(bottom, last.1));
        self.ends(Ends::Flat);
        pen.line(self, (left - half, top), (right + half, top));
        pen.line(self, (right, top - half), (right, bottom + half));
        pen.line(self, (right + half, bottom), (left - half, bottom));
        pen.line(self, (left, bottom + half), (left, top - half));
    }

    pub fn background(&mut self, area: Area, border: Option<Border>, clip: Area, color: u16) {
        if self.is_viewpoint() {
            if !area.misses(clip) {
                self.unlined(area, clip, color);
            }
            return;
        }
        // Of a double border only one line counts.
        let area = border.filter(|b| b.inside == Inside::Text).map_or(area, |b| {
            let line = b.stroke.width;
            Area { x: b.area.x + line / 2, y: b.area.y + line / 2, width: b.area.width - line, height: b.area.height - line }
        });
        self.area(area, clip, color);
    }

    /// Fills an area as ViewPoint does, which sets a line of no width first.
    pub fn unlined(&mut self, area: Area, clip: Area, color: u16) {
        self.width(0);
        self.area(area, clip, color);
    }

    /// An area in whole points, however large the points of the page are.
    fn even(&mut self, Area { x, y, width, height }: Area) {
        let [x, y, width, height] = [x, y, width, height].map(|points| Grid::POINTS.micas(points));
        self.area_of((x, y), (width, height));
    }

    pub fn whiten(&mut self, area: Area) {
        self.gray((0, 1));
        self.even(area);
        self.gray((1, 1));
    }

    /// Captions in graphics have a pattern without a dot behind them.
    pub fn caption(&mut self, area: Area) {
        const NONE: Dots = [0; 16];
        self.dots(NONE);
        let Area { x, y, width, height } = area;
        let [x, y, width, height] = [x, y, width, height].map(|points| points * 35_278 / 1000);
        if self.is_viewpoint() {
            self.area_of((x, y), (width, height));
        } else {
            self.rectangle((x + width, y + height), (x, y));
        }
        self.gray((1, 1));
    }

    pub fn border(&mut self, border: &Border, clip: Area) {
        let Border { stroke, area, whole, .. } = *border;
        // The lines around graphics lie half outside.
        let out = if border.inside == Inside::Frame && !self.is_viewpoint() && !self.is_x() { (border.thickness() + 1) / 2 } else { 0 };
        if area.wider(out).misses(clip) {
            return;
        }
        let shows = !clip.within(area).is_empty();
        if self.is_star() && matches!(border.edge, Edge::Frame | Edge::TableFrame) {
            self.count_from(whole.corner());
        }
        let clip = match (border.inside, border.edge) {
            // ViewPoint cuts off nothing of a table's, but half a line of one
            // point at the left.
            (Inside::Text, Edge::TableFrame) if self.is_viewpoint() && !self.is_star() => {
                let before = stroke.width / 2;
                Area { x: whole.x - before, y: whole.y - before, width: before + whole.width + stroke.width, height: before + whole.height + stroke.width }
            }
            (Inside::Text, _) => clip.within(whole),
            (Inside::Frame, _) => clip,
        };
        match (border.edge, border.inside) {
            (Edge::Button, _) => self.button(border, clip),
            (Edge::Frame | Edge::TableFrame, inside) => {
                // What is in a frame leaves another gray.
                if !self.is_x() && !self.is_viewpoint() && shows {
                    self.black();
                }
                let Area { x, y, width, height } = area;
                // The middle of the line, as near as whole points allow.
                let half = if inside == Inside::Text { border.thickness() / 2 } else { 0 };
                let middle = if self.is_viewpoint() && inside == Inside::Text { if border.edge == Edge::Frame || self.is_star() { border.middle() } else { area } } else { Area { x: x + half, y: y + half, width: width - 2 * half, height: height - 2 * half } };
                self.around(middle, Pen::new(self.grid(), stroke.width, stroke.pattern, stroke.color, clip));
            }
            (edge @ (Edge::Table | Edge::DottedTable), _) => {
                let (width, out, Area { x, y, width: across, height }) = if edge == Edge::Table {
                    (stroke.width, 0, area)
                } else {
                    let (stroke, area) = border.dotted();
                    (stroke.width, 1, area)
                };
                let window = if self.is_star() { SHEET } else { Area { x: whole.x - out, y: whole.y - out, width: whole.width + 2 * out, height: whole.height + 2 * out } };
                let pen = Pen::new(self.grid(), width, stroke.pattern, stroke.color, window);
                let [top, bottom] = [y, y + height].map(|y| [Point { x, y }, Point { x: x + across, y }]);
                let [right, left] = [x + across, x].map(|x| [Point { x, y }, Point { x, y: y + height }]);
                // On Star only the sides go around the corners.
                let across = if self.is_star() { End::Flush } else { End::Square };
                for ([from, to], end) in [(top, across), (bottom, across), (right, End::Square), (left, End::Square)] {
                    pen.alone(self, from, to, [end; 2]);
                }
            }
        }
    }

    /// A button's border has its corners cut.
    fn button(&mut self, border: &Border, clip: Area) {
        const SHARE: i32 = 8;
        const SHORTEST: i32 = 4;
        // Each line of a double one is as wide as all of it should be.
        let border = Border { stroke: Stroke { width: border.thickness(), ..border.stroke }, ..*border };
        let Area { x, y, width, height } = border.middle();
        let cut = (width.min(height) / SHARE).max(SHORTEST);
        let (right, bottom) = (x + width, y + height);
        let pen = Pen::new(self.grid(), border.stroke.width, border.stroke.pattern, border.stroke.color, clip);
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
        let window = if self.is_star() { SHEET } else { rule.framed.unwrap_or(clip) };
        Pen::new(self.grid(), rule.stroke.width, rule.stroke.pattern, rule.stroke.color, window).alone(self, Point { x: rule.x, y: rule.y }, Point { x, y }, [End::Flush; 2]);
    }
}
