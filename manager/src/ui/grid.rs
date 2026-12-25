//! Tables: a band of headings that sort and whose edges drag, then rows
//! of one height, only those in view drawn, so ten thousand cost what
//! forty do.  A row is chosen by a click anywhere in it; its text can be
//! dragged over and copied.

use super::kit::{column_widths, set_column_widths, Sort, Ticked};
use super::style;
use eframe::egui::{self, Align2, Color32, Layout, RichText, Sense};

/// The height of the headings and of a row.
pub const HEAD: f32 = 24.;
pub const ROW: f32 = 23.;
/// Space at each side of a cell.
const PAD: f32 = 8.;
/// No column is narrower than this.
const LEAST: f32 = 30.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Middle,
}

/// A column: its heading and its width, until it is dragged.
#[derive(Clone, Debug)]
pub struct Col {
    pub title: String,
    /// None shares what the others leave.
    width: Option<f32>,
    side: Side,
}

impl Col {
    pub fn new(title: impl Into<String>, width: f32) -> Col {
        Col { title: title.into(), width: Some(width), side: Side::Left }
    }
    /// The column, or one of several, that takes the room left.
    pub fn rest(title: impl Into<String>) -> Col {
        Col { title: title.into(), width: None, side: Side::Left }
    }
    /// Numbers: against the right edge.
    pub fn right(mut self) -> Col {
        self.side = Side::Right;
        self
    }
    pub fn middle(mut self) -> Col {
        self.side = Side::Middle;
        self
    }
}

/// What was clicked in a table this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Clicked {
    /// The row chosen, by a click or by the arrow keys, and its column.
    pub row: Option<usize>,
    pub column: usize,
    /// By a click, not by a key.
    pub clicked: bool,
    /// By the other button, or a long touch; only where rows have a menu
    /// ([`Grid::menus`]).
    pub menu: bool,
    pub double: bool,
    /// A heading clicked, sorted by or not.
    pub heading: Option<usize>,
}

pub struct Grid<'a> {
    id: &'a str,
    columns: &'a [Col],
    sort: Option<&'a mut Sort>,
    selected: Option<usize>,
    /// The rows ticked, when the first column has a box in each.
    ticks: Option<Ticked>,
    row: f32,
    /// More rows that are chosen.
    marked: Option<&'a dyn Fn(usize) -> bool>,
    menus: bool,
    /// As tall as its rows, up to this; None fills the room there is.
    fit: Option<f32>,
}

/// Each column's width: as dragged before (`saved`), else its own; those
/// without one share the room left of `room`, and all shrink together
/// when there is not enough.  One column always takes the rest.
fn widths(columns: &[Col], saved: Option<&Vec<f32>>, room: f32) -> Vec<f32> {
    let saved = saved.filter(|s| s.len() == columns.len());
    let rest = columns.iter().rposition(|c| c.width.is_none()).unwrap_or(columns.len().saturating_sub(1));
    let fixed: Vec<Option<f32>> = columns.iter().enumerate().map(|(i, c)| if i == rest { None } else { saved.and_then(|s| s.get(i)).copied().or(c.width).map(|w| w.max(LEAST)) }).collect();
    let sharing = fixed.iter().filter(|w| w.is_none()).count().max(1) as f32;
    let used: f32 = fixed.iter().flatten().sum();
    let share = ((room - used) / sharing).max(80.);
    let all = used + share * sharing;
    let scale = if all > room && all > 0. { (room / all).max(0.) } else { 1. };
    fixed.into_iter().map(|w| w.unwrap_or(share) * scale).collect()
}

impl<'a> Grid<'a> {
    /// A table; `id` is what its columns' widths are remembered by.
    pub fn new(id: &'a str, columns: &'a [Col]) -> Grid<'a> {
        Grid { id, columns, sort: None, selected: None, ticks: None, row: ROW, marked: None, menus: false, fit: None }
    }
    pub fn sort(mut self, sort: &'a mut Sort) -> Grid<'a> {
        self.sort = Some(sort);
        self
    }
    pub fn selected(mut self, row: Option<usize>) -> Grid<'a> {
        self.selected = row;
        self
    }
    /// Rows chosen besides the one the arrow keys move from.
    pub fn marked(mut self, marked: &'a dyn Fn(usize) -> bool) -> Grid<'a> {
        self.marked = Some(marked);
        self
    }
    /// Rows have a menu: the other button is told of too.
    pub fn menus(mut self) -> Grid<'a> {
        self.menus = true;
        self
    }
    /// Rows of another height, as for a finger.
    pub fn row_height(mut self, height: f32) -> Grid<'a> {
        self.row = height;
        self
    }
    /// The first column is of boxes; the one over them shows this, and a
    /// click on it is the first heading's.
    pub fn ticks(mut self, ticks: Option<Ticked>) -> Grid<'a> {
        self.ticks = ticks;
        self
    }
    pub fn fit(mut self, most: f32) -> Grid<'a> {
        self.fit = Some(most);
        self
    }

    /// Draw it; `cell(row, column, ui)` draws a cell.
    pub fn show(mut self, ui: &mut egui::Ui, rows: usize, mut cell: impl FnMut(usize, usize, &mut egui::Ui)) -> Clicked {
        let mut clicked = Clicked::default();
        ui.push_id(self.id, |ui| {
            ui.spacing_mut().item_spacing.y = 0.;
            let room = ui.available_width();
            let saved = column_widths(ui.ctx());
            let widths = widths(self.columns, saved.get(self.id), room);
            self.headings(ui, &widths, &mut clicked);
            let height = self.fit.unwrap_or_else(|| ui.available_height()).max(self.row);
            let shrink = self.fit.is_some();
            egui::ScrollArea::vertical().id_salt("rows").max_height(height).auto_shrink([false, shrink]).show_viewport(ui, |ui, view| {
                ui.set_width(room);
                ui.set_height(rows as f32 * self.row);
                let top = ui.max_rect().top();
                let left = ui.max_rect().left();
                let first = (view.min.y / self.row).floor().max(0.) as usize;
                let last = ((view.max.y / self.row).ceil().max(0.) as usize).min(rows);
                for r in first..last {
                    let rect = egui::Rect::from_min_size(egui::pos2(left, top + r as f32 * self.row), egui::vec2(room, self.row));
                    let over = ui.rect_contains_pointer(rect);
                    let v = ui.visuals();
                    let fill = if self.selected == Some(r) || self.marked.is_some_and(|m| m(r)) {
                        v.selection.bg_fill
                    } else if over {
                        v.selection.bg_fill.gamma_multiply(0.35)
                    } else {
                        Color32::TRANSPARENT
                    };
                    let inside = rect.with_max_y(rect.bottom() - 1.);
                    ui.painter().rect_filled(inside, 0., fill);
                    ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, style::hairline(v));
                    let mut x = rect.left();
                    for (c, w) in widths.iter().enumerate() {
                        let box_ = egui::Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(*w, self.row - 1.));
                        let layout = match self.columns.get(c).map(|c| c.side) {
                            Some(Side::Right) => Layout::right_to_left(egui::Align::Center),
                            Some(Side::Middle) => Layout::centered_and_justified(egui::Direction::LeftToRight),
                            Some(Side::Left) | None => Layout::left_to_right(egui::Align::Center),
                        };
                        let mut child = ui.new_child(egui::UiBuilder::new().id_salt((r, c)).max_rect(box_.shrink2(egui::vec2(PAD, 0.))).layout(layout));
                        child.set_clip_rect(box_.intersect(ui.clip_rect()));
                        child.spacing_mut().item_spacing.x = 6.;
                        child.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                        cell(r, c, &mut child);
                        if over && ui.input(|i| i.pointer.interact_pos().is_some_and(|p| box_.x_range().contains(p.x))) {
                            let (one, two) = ui.input(|i| (i.pointer.primary_clicked(), i.pointer.button_double_clicked(egui::PointerButton::Primary)));
                            let menu = self.menus && ui.input(|i| i.pointer.secondary_clicked());
                            if one || menu {
                                clicked = Clicked { row: Some(r), column: c, clicked: true, menu, double: two, heading: None };
                            }
                        }
                        x += w;
                    }
                }
                self.arrows(ui, rows, top, &mut clicked);
            });
        });
        clicked
    }

    /// Up and Down move the choice while the pointer is over the table and
    /// nothing is being typed in.
    fn arrows(&self, ui: &egui::Ui, rows: usize, top: f32, clicked: &mut Clicked) {
        let Some(at) = self.selected else { return };
        if rows == 0 || ui.ctx().memory(|m| m.focused().is_some()) || !ui.rect_contains_pointer(ui.clip_rect()) {
            return;
        }
        let to = ui.input(|i| match (i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::ArrowDown)) {
            (true, false) => Some(at.saturating_sub(1)),
            (false, true) => Some((at + 1).min(rows - 1)),
            (true, true) | (false, false) => None,
        });
        if let Some(r) = to.filter(|r| *r != at) {
            clicked.row = Some(r);
            let y = top + r as f32 * self.row;
            ui.scroll_to_rect(egui::Rect::from_x_y_ranges(ui.max_rect().x_range(), y..=y + self.row), None);
        }
    }

    fn headings(&mut self, ui: &mut egui::Ui, widths: &[f32], clicked: &mut Clicked) {
        let (band, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), HEAD), Sense::hover());
        let v = ui.visuals().clone();
        ui.painter().rect_filled(band, 0., style::head_fill(&v));
        ui.painter().hline(band.x_range(), band.bottom() - 0.5, style::line(&v));
        let mut x = band.left();
        for (i, (c, w)) in self.columns.iter().zip(widths).enumerate() {
            let rect = egui::Rect::from_min_size(egui::pos2(x, band.top()), egui::vec2(*w, HEAD - 1.));
            x += w;
            let sorted = self.sort.as_ref().filter(|s| s.column == i).map(|s| s.descending);
            if let Some(ticked) = self.ticks.filter(|_| i == 0) {
                let mut on = ticked == Ticked::All;
                let mut child = ui.new_child(egui::UiBuilder::new().id_salt("every row").max_rect(rect.shrink2(egui::vec2(PAD, 0.))).layout(Layout::left_to_right(egui::Align::Center)));
                let every = child.add(egui::Checkbox::without_text(&mut on).indeterminate(ticked == Ticked::Some));
                every.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, t!("shared-every-row")));
                if every.clicked() {
                    clicked.heading = Some(0);
                }
                continue;
            }
            let sense = if self.sort.is_some() || c.title.is_empty() { Sense::click() } else { Sense::hover() };
            let r = ui.interact(rect.shrink2(egui::vec2(3., 0.)), ui.scope_id().with(("heading", i)), sense);
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ColumnHeader, true, &c.title));
            if r.clicked() {
                clicked.heading = Some(i);
                if let Some(s) = self.sort.as_deref_mut().filter(|_| !c.title.is_empty()) {
                    *s = Sort { column: i, descending: s.column == i && !s.descending };
                }
            }
            let color = if sorted.is_some() || r.hovered() && self.sort.is_some() { v.strong_text_color() } else { style::secondary(&v) };
            let inner = rect.shrink2(egui::vec2(PAD, 0.));
            let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
            let galley = egui::WidgetText::from(RichText::new(&c.title).color(color)).into_galley(ui, Some(egui::TextWrapMode::Truncate), (inner.width() - if sorted.is_some() { 12. } else { 0. }).max(0.), egui::TextStyle::Body);
            let size = galley.size();
            let at = match c.side {
                Side::Left => Align2::LEFT_CENTER.align_size_within_rect(size, inner).min,
                Side::Right => Align2::RIGHT_CENTER.align_size_within_rect(size, if sorted.is_some() { inner.with_max_x(inner.right() - 12.) } else { inner }).min,
                Side::Middle => Align2::CENTER_CENTER.align_size_within_rect(size, inner).min,
            };
            p.galley(at, galley, color);
            if let Some(down) = sorted {
                let m = egui::pos2(at.x + size.x + 8., rect.center().y);
                let tip = if down { 2.5 } else { -2.5 };
                p.add(egui::Shape::convex_polygon(vec![m + egui::vec2(-3.5, -tip), m + egui::vec2(3.5, -tip), m + egui::vec2(0., tip)], color, egui::Stroke::NONE));
            }
            if i + 1 < widths.len() {
                ui.painter().vline(rect.right() - 0.5, rect.y_range(), style::line(&v));
                let grip = egui::Rect::from_center_size(egui::pos2(rect.right(), rect.center().y), egui::vec2(6., HEAD));
                let g = ui.interact(grip, ui.scope_id().with(("edge", i)), Sense::drag()).on_hover_and_drag_cursor(egui::CursorIcon::ResizeHorizontal);
                if g.dragged() && g.drag_delta().x != 0. {
                    self.drag(ui.ctx(), widths, i, g.drag_delta().x);
                }
            }
        }
    }

    /// The edge right of column `i` moved: what one column gains the next
    /// loses.
    fn drag(&self, ctx: &egui::Context, widths: &[f32], i: usize, by: f32) {
        let (Some(left), Some(right)) = (widths.get(i), widths.get(i + 1)) else { return };
        let by = by.clamp((LEAST - left).min(0.), (right - LEAST).max(0.));
        let mut now = widths.to_vec();
        for (n, by) in [(i, by), (i + 1, -by)] {
            if let Some(w) = now.get_mut(n) {
                *w += by;
            }
        }
        let mut all = column_widths(ctx);
        all.insert(self.id.to_string(), now);
        set_column_widths(ctx, all);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_without_a_width_share_what_the_others_leave() {
        let c = [Col::new("a", 100.), Col::rest("b"), Col::rest("c")];
        assert_eq!(widths(&c, None, 500.), [100., 200., 200.]);
        assert_eq!(widths(&c, Some(&vec![140., 110., 250.]), 500.), [140., 110., 250.], "as it was dragged");
        assert_eq!(widths(&c, Some(&vec![140., 110., 250.]), 600.), [140., 110., 350.], "and one takes the rest in a wider window");
        assert_eq!(widths(&c, Some(&vec![140.]), 500.), [100., 200., 200.], "widths of another table's columns are not taken");
        let fixed = [Col::new("a", 100.), Col::new("b", 100.)];
        assert_eq!(widths(&fixed, None, 500.), [100., 400.], "the last takes the rest");
    }

    #[test]
    fn columns_shrink_together_when_there_is_no_room() {
        let w = widths(&[Col::new("a", 300.), Col::new("b", 300.), Col::rest("c")], None, 340.);
        assert!((w.iter().sum::<f32>() - 340.).abs() < 0.1, "{w:?}");
    }

    /// Only the rows in view are drawn, however many there are.
    #[test]
    fn a_long_table_draws_the_rows_in_view_and_no_others() {
        let ctx = egui::Context::default();
        style::install(&ctx);
        let input = || egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600., 400.))), ..Default::default() };
        let mut drawn = std::collections::BTreeSet::new();
        for _ in 0..2 {
            drawn.clear();
            let mut out = ctx.run_ui(input(), |ui| {
                Grid::new("long", &[Col::rest("Name")]).show(ui, 50_000, |r, _, ui| {
                    drawn.insert(r);
                    ui.label("x");
                });
            });
            out.textures_delta.clear();
        }
        assert!(drawn.contains(&0) && drawn.len() < 25, "{}", drawn.len());
    }
}
