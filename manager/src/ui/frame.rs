//! What every page is built of: a title with its switch and buttons,
//! folder tabs, bands of controls, bordered panels, and panes below or
//! beside a table whose edge drags.

use super::{style, widgets};
use eframe::egui::{self, Align, Color32, Layout, RichText, Sense};

/// The space left and right of a title, a toolbar and a form.
pub const EDGE: f32 = 12.;
const TITLE: f32 = 42.;
const TABS: f32 = 28.;
/// A band with buttons in it leaves as much room over them as under them,
/// down to its line.
pub const BAR: f32 = 37.;
const BAND: f32 = 35.;

/// A strip across the page, `height` tall, its contents in one row
/// `edge` in from its sides, centered over the line at its bottom.
fn strip<R>(ui: &mut egui::Ui, height: f32, edge: f32, fill: Color32, content: impl FnOnce(&mut egui::Ui) -> R) -> (egui::Rect, R) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), Sense::hover());
    ui.painter().rect_filled(rect, 0., fill);
    let mut row = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(egui::vec2(edge, 0.)).with_max_y(rect.bottom() - 1.)).layout(Layout::left_to_right(Align::Center)));
    row.spacing_mut().item_spacing.x = 6.;
    let r = content(&mut row);
    (rect, r)
}

/// What belongs at the right of a strip, given right to left.
pub fn right<R>(ui: &mut egui::Ui, content: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.with_layout(Layout::right_to_left(Align::Center), content).inner
}

/// A page's title; `row` adds what follows it (use `right`).
pub fn title<R>(ui: &mut egui::Ui, text: &str, row: impl FnOnce(&mut egui::Ui) -> R) -> R {
    title_after(ui, |_| {}, text, row)
}

/// A page's title with something (its service's switch) before it.
pub fn title_after<R>(ui: &mut egui::Ui, before: impl FnOnce(&mut egui::Ui), text: &str, row: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let fill = style::page_fill(ui.visuals());
    strip(ui, TITLE, EDGE, fill, |ui| {
        ui.spacing_mut().item_spacing.x = 10.;
        before(ui);
        ui.label(RichText::new(text).heading().color(ui.visuals().strong_text_color()));
        ui.spacing_mut().item_spacing.x = 6.;
        row(ui)
    })
    .1
}

/// A tab: what it shows, its name and how many things are on it.
pub struct Tab<T> {
    pub is: T,
    pub name: String,
    pub count: Option<usize>,
}

impl<T> Tab<T> {
    pub fn new(is: T, name: impl Into<String>) -> Tab<T> {
        Tab { is, name: name.into(), count: None }
    }
    pub fn count(mut self, n: usize) -> Tab<T> {
        self.count = Some(n);
        self
    }
}

/// The space at each side of a tab's name, and whether the counts show:
/// tabs that don't fit stand closer, then go without their counts.
fn tab_room(room: f32, tabs: usize, names: f32, counts: f32) -> (f32, bool) {
    const LEAST: f32 = 5.;
    let sides = 2. * tabs.max(1) as f32;
    let pad = |text: f32| ((room - text) / sides).floor().min(EDGE);
    let with_counts = pad(names + counts);
    if with_counts >= LEAST {
        (with_counts, true)
    } else {
        (pad(names).max(LEAST), false)
    }
}

/// Folder tabs over what they show, on `fill`; `row` adds what is right
/// of them.  True when another was chosen.
fn tabs_on<T: Copy + PartialEq>(ui: &mut egui::Ui, height: f32, fill: Color32, tabs: &[Tab<T>], current: &mut T, row: impl FnOnce(&mut egui::Ui)) -> bool {
    let mut changed = false;
    let (strip_rect, open) = strip(ui, height, EDGE, fill, |ui| {
        ui.spacing_mut().item_spacing.x = 2.;
        let mut open = None;
        let bottom = ui.max_rect().bottom() + 1.;
        let v = ui.visuals().clone();
        let mut drawn = Vec::with_capacity(tabs.len());
        for t in tabs {
            let on = *current == t.is;
            let color = if on { v.strong_text_color() } else { style::secondary(&v) };
            let name = if on { widgets::strong(ui, &t.name) } else { RichText::new(&t.name).color(color) };
            let name = egui::WidgetText::from(name).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body);
            let count = t.count.map(|n| egui::WidgetText::from(RichText::new(super::kit::count(n as f64)).color(style::secondary(&v))).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body));
            drawn.push((t, on, color, name, count));
        }
        let names: f32 = drawn.iter().map(|(_, _, _, name, _)| name.size().x).sum();
        let counts: f32 = drawn.iter().filter_map(|(_, _, _, _, count)| count.as_ref()).map(|c| c.size().x + 6.).sum();
        let (pad, counted) = tab_room(ui.available_width() - 2. * tabs.len() as f32, tabs.len(), names, counts);
        for (t, on, color, name, count) in drawn {
            let count = count.filter(|_| counted);
            let wide = name.size().x + count.as_ref().map_or(0., |c| c.size().x + 6.) + 2. * pad;
            let (slot, r) = ui.allocate_exact_size(egui::vec2(wide, height - 1.), Sense::click());
            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, &t.name));
            let rect = egui::Rect::from_min_max(egui::pos2(slot.left(), bottom - TABS + 1.), egui::pos2(slot.right(), bottom));
            if on {
                open = Some(rect);
                let round = egui::CornerRadius { nw: style::RADIUS, ne: style::RADIUS, sw: 0, se: 0 };
                ui.painter().rect(rect, round, style::page_fill(&v), style::line(&v), egui::StrokeKind::Inside);
            }
            let color = if r.hovered() { v.strong_text_color() } else { color };
            let y = rect.center().y;
            let size = name.size();
            ui.painter().galley(egui::pos2(rect.left() + pad, y - size.y / 2.), name, color);
            if let Some(c) = count {
                ui.painter().galley(egui::pos2(rect.left() + pad + size.x + 6., y - c.size().y / 2.), c, color);
            }
            if r.clicked() && !on {
                *current = t.is;
                changed = true;
            }
        }
        right(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 6.;
            row(ui);
        });
        open
    });
    // The line under the tabs opens where the one shown is.
    let line = style::line(ui.visuals());
    let y = strip_rect.bottom() - 0.5;
    match open {
        Some(tab) => {
            ui.painter().hline(strip_rect.left()..=tab.left(), y, line);
            ui.painter().hline(tab.right()..=strip_rect.right(), y, line);
            ui.painter().hline(tab.left() + 1.0..=tab.right() - 1.0, y, egui::Stroke::new(1.0_f32, style::page_fill(ui.visuals())));
        }
        None => drop(ui.painter().hline(strip_rect.x_range(), y, line)),
    }
    changed
}

/// A page's tabs, under its title.
pub fn tabs<T: Copy + PartialEq>(ui: &mut egui::Ui, tabs: &[Tab<T>], current: &mut T) -> bool {
    let fill = style::page_fill(ui.visuals());
    tabs_on(ui, TABS, fill, tabs, current, |_| {})
}

/// Tabs in the band over a table, on the tone of what heads it.
pub fn tabs_over<T: Copy + PartialEq>(ui: &mut egui::Ui, tabs: &[Tab<T>], current: &mut T, row: impl FnOnce(&mut egui::Ui)) -> bool {
    let fill = style::head_fill(ui.visuals());
    tabs_on(ui, BAND, fill, tabs, current, row)
}

/// A band of buttons and filters over what they work on.
pub fn bar<R>(ui: &mut egui::Ui, row: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let fill = style::head_fill(ui.visuals());
    let (rect, r) = strip(ui, BAR, EDGE, fill, row);
    ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, style::line(ui.visuals()));
    r
}

/// A band at the bottom of the room left, under a line, for what is done
/// with what stands over it. `id` must be unique in the window.
pub fn foot<R>(ui: &mut egui::Ui, id: &str, row: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let fill = style::head_fill(ui.visuals());
    egui::Panel::bottom(egui::Id::unique(("manager-foot", id.to_owned())))
        .exact_size(BAR)
        .frame(egui::Frame::new())
        .show(ui, |ui| {
            let (rect, r) = strip(ui, BAR, EDGE, fill, row);
            ui.painter().hline(rect.x_range(), rect.top() + 0.5, style::line(ui.visuals()));
            r
        })
        .inner
}

/// A band of facts, each its name and its value; `row` adds what is right
/// of them.
pub fn facts(ui: &mut egui::Ui, facts: &[(String, String)], row: impl FnOnce(&mut egui::Ui)) {
    bar(ui, |ui| {
        for (name, value) in facts {
            widgets::quiet(ui, name);
            ui.add(egui::Label::new(widgets::strong(ui, value)).selectable(true));
            ui.add_space(12.);
        }
        right(ui, row);
    });
}

/// A line between groups of buttons in a bar.
pub fn separator(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(9., 18.), Sense::hover());
    ui.painter().vline(rect.center().x, rect.y_range(), style::line(ui.visuals()));
}

/// The title of a pane, with its buttons (use `right`).
pub fn band<R>(ui: &mut egui::Ui, title: &str, row: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let fill = style::head_fill(ui.visuals());
    let (rect, r) = strip(ui, BAND, EDGE, fill, |ui| {
        ui.label(widgets::strong(ui, title));
        row(ui)
    });
    ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, style::line(ui.visuals()));
    r
}

/// Revert and Save at the right of a band; what was pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edited {
    Revert,
    Save,
}

pub fn revert_save(ui: &mut egui::Ui, changed: bool, can_save: bool) -> Option<Edited> {
    right(ui, |ui| {
        let save = ui.add_enabled(changed && can_save, egui::Button::new(t!("shared-save"))).clicked();
        let revert = ui.add_enabled(changed, egui::Button::new(t!("shared-revert"))).clicked();
        match (save, revert) {
            (true, _) => Some(Edited::Save),
            (false, true) => Some(Edited::Revert),
            (false, false) => None,
        }
    })
}

/// A bordered panel with its title in a band; `row` adds what is at the
/// title's right.
pub fn panel<R>(ui: &mut egui::Ui, title: &str, row: impl FnOnce(&mut egui::Ui), content: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let r = egui::Frame::new()
        .stroke(style::line(ui.visuals()))
        .fill(style::page_fill(ui.visuals()))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.;
            ui.set_width(ui.available_width());
            let fill = style::head_fill(ui.visuals());
            let (rect, ()) = strip(ui, BAND, 8., fill, |ui| {
                ui.label(widgets::strong(ui, title));
                right(ui, row);
            });
            ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, style::line(ui.visuals()));
            content(ui)
        });
    r.inner
}

/// Space inside a pane or a panel, for a form.
pub fn padded<R>(ui: &mut egui::Ui, content: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(EDGE as i8, 10))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.;
            content(ui)
        })
        .inner
}

/// A page of panels, scrolled, with room around them.
pub fn panels<R>(ui: &mut egui::Ui, content: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::new()
                .inner_margin(egui::Margin { left: EDGE as i8, right: EDGE as i8, top: 1, bottom: EDGE as i8 })
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 10.;
                    content(ui)
                })
                .inner
        })
        .inner
}

/// Panels side by side, of equal width.
pub fn row_of(ui: &mut egui::Ui, count: usize, each: impl FnMut(&mut egui::Ui, usize)) {
    row_shares(ui, &vec![1.; count], each);
}

/// Panels side by side, each as wide as its share of the row.
pub fn row_shares(ui: &mut egui::Ui, shares: &[f32], mut each: impl FnMut(&mut egui::Ui, usize)) {
    const GAP: f32 = 10.;
    let all: f32 = shares.iter().sum::<f32>().max(1.);
    let room = ui.available_width() - GAP * shares.len().saturating_sub(1) as f32;
    let mut at = ui.available_rect_before_wrap();
    let mut bottom = at.top();
    for (n, share) in shares.iter().enumerate() {
        let rect = at.with_max_x(at.left() + room * share / all);
        let mut child = ui.new_child(egui::UiBuilder::new().id_salt(("row", n)).max_rect(rect).layout(Layout::top_down(Align::Min)));
        each(&mut child, n);
        bottom = bottom.max(child.min_rect().bottom());
        at.min.x = rect.right() + GAP;
    }
    ui.allocate_exact_size(egui::vec2(ui.available_width(), bottom - at.top()), Sense::hover());
}

/// Which edge of the room a pane stands at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum At {
    Top,
    Bottom,
    Left,
    Right,
}

/// A pane at an edge of the room left, `size` deep until dragged; what
/// is drawn after it has the rest.  `id` must be unique in the window.
pub fn pane<R>(ui: &mut egui::Ui, at: At, id: &str, size: f32, content: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let fill = style::page_fill(ui.visuals());
    let room = match at {
        At::Top | At::Bottom => ui.available_height(),
        At::Left | At::Right => ui.available_width(),
    };
    let most = (room - 120.).max(80.);
    let id = egui::Id::unique(("manager-pane", id.to_owned()));
    let panel = match at {
        At::Top => egui::Panel::top(id),
        At::Bottom => egui::Panel::bottom(id),
        At::Left => egui::Panel::left(id),
        At::Right => egui::Panel::right(id),
    };
    panel
        .resizable(true)
        .default_size(size.min(most))
        .size_range(80.0_f32.min(most)..=most)
        .frame(egui::Frame::new().fill(fill))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.;
            // The pane stays as deep as it was dragged, whatever is in it.
            ui.set_min_size(ui.available_size());
            content(ui)
        })
        .inner
}

/// "1–100 of 3,122" and the buttons to the pages before and after.
pub fn pager(ui: &mut egui::Ui, offset: &mut usize, shown: usize, total: usize, page: usize) -> bool {
    let was = *offset;
    let next = ui.add_enabled(*offset + shown < total, egui::Button::new("›").min_size(egui::vec2(24., style::CONTROL)));
    if next.clicked() {
        *offset += page;
    }
    let before = ui.add_enabled(*offset > 0, egui::Button::new("‹").min_size(egui::vec2(24., style::CONTROL)));
    if before.clicked() {
        *offset = offset.saturating_sub(page);
    }
    let n = |x: usize| super::kit::count(x as f64);
    let first = if shown == 0 { 0 } else { was + 1 };
    ui.label(if page == 1 { t!("shared-page-one", page = n(first), total = n(total)) } else { t!("shared-page-of", first = n(first), last = n(was + shown), total = n(total)) });
    *offset != was
}

/// A button that opens a menu: a triangle follows its text.
pub fn menu_button(ui: &mut egui::Ui, enabled: bool, text: &str) -> egui::Response {
    let r = ui.add_enabled(enabled, egui::Button::new(format!("{text}     ")));
    twist(ui, egui::pos2(r.rect.right() - 13., r.rect.center().y), true);
    r
}

/// A choice from a list, as a menu button showing what is chosen.
pub fn choice<T: Clone + PartialEq>(ui: &mut egui::Ui, id: &str, width: f32, current: &mut T, all: &[(T, String)]) -> bool {
    let was = current.clone();
    let shown = all.iter().find(|(t, _)| *t == *current).map(|(_, s)| s.clone()).unwrap_or_default();
    egui::ComboBox::from_id_salt(id).width(width).truncate().selected_text(shown).show_ui(ui, |ui| {
        for (t, name) in all {
            ui.selectable_value(current, t.clone(), name);
        }
    });
    *current != was
}

/// A setting picked from `all`, sent to the server as it is and shown by
/// its label.
pub fn setting(ui: &mut egui::Ui, id: &str, width: f32, value: &mut String, all: &[&str], label: fn(&str) -> String) -> bool {
    let all: Vec<(String, String)> = all.iter().map(|x| ((*x).to_string(), label(x))).collect();
    choice(ui, id, width, value, &all)
}

/// A row of a sidebar or a list of names: full width, chosen or not,
/// with a count or a mark at its right drawn by the caller.
pub fn name_row(ui: &mut egui::Ui, indent: f32, name: RichText, selected: bool) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(egui::vec2(ui.available_width(), super::grid::ROW), Sense::click());
    if ui.is_rect_visible(rect) {
        let v = ui.visuals();
        let fill = if selected {
            v.selection.bg_fill
        } else if r.hovered() {
            v.selection.bg_fill.gamma_multiply(0.35)
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, 0., fill);
        let color = ui.visuals().text_color();
        let room = (rect.width() - indent - 26.).max(20.);
        let galley = egui::WidgetText::from(name).into_galley(ui, Some(egui::TextWrapMode::Truncate), room, egui::TextStyle::Body);
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListItem, true, selected, galley.text()));
        ui.painter().galley(egui::pos2(rect.left() + indent, rect.center().y - galley.size().y / 2.), galley, color);
    }
    r
}

/// Text at the right edge of a row, `from_right` in from it; returns
/// where it starts.
pub fn at_right(ui: &egui::Ui, rect: egui::Rect, from_right: f32, text: &str, color: Color32) -> f32 {
    let r = ui.painter().text(egui::pos2(rect.right() - from_right, rect.center().y), egui::Align2::RIGHT_CENTER, text, egui::TextStyle::Body.resolve(ui.style()), color);
    r.left()
}

/// The triangle of something that opens, pointing down when it is open.
pub fn twist(ui: &egui::Ui, center: egui::Pos2, open: bool) {
    let pts = if open { [(-4., -2.5), (4., -2.5), (0., 2.5)] } else { [(-2.5, -4.), (2.5, 0.), (-2.5, 4.)] };
    let pts = pts.into_iter().map(|(x, y)| center + egui::vec2(x, y)).collect();
    ui.painter().add(egui::Shape::convex_polygon(pts, style::secondary(ui.visuals()), egui::Stroke::NONE));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_that_do_not_fit_stand_closer_then_lose_their_counts() {
        assert_eq!(tab_room(1000., 5, 400., 100.), (EDGE, true));
        assert_eq!(tab_room(580., 5, 400., 100.), (8., true));
        assert_eq!(tab_room(500., 5, 400., 100.), (10., false));
    }
}
