//! What the pages share: the page context (`Here`), calls whose answers
//! come later (`Fetch`), confirmations, notes in the corner, tables,
//! graphs and the words for times and sizes.

use super::icons::{self, Icon};
use super::{style, widgets};
use crate::alarms::Severity;
use crate::fleet::{Allowed, Connection, Link, Purpose, Snapshot};
use crate::model::Scope;
use eframe::egui::{self, Color32, RichText};
use serde::de::DeserializeOwned;
use std::collections::BTreeMap;
use serde_json::Value;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A change asked for and not yet answered.
pub struct Pending {
    pub server: String,
    pub id: u64,
    /// What it does, for the note when it is done ("Started Mail Service").
    pub label: String,
}

/// A question before a change that is hard to take back.
pub struct Confirm {
    pub title: String,
    pub text: String,
    pub button: String,
    pub destructive: bool,
    pub server: String,
    /// The calls to make when confirmed, in order.
    pub calls: Vec<(String, Value)>,
    /// The note when they are done.
    pub done: String,
    /// Not calls: take this server out of the manager.
    pub forget: Option<String>,
}

impl Confirm {
    pub fn forget(label: &str) -> Confirm {
        Confirm {
            title: t!("kit-remove-server-title"),
            text: t!("kit-remove-server-text", server = label),
            button: t!("kit-remove-server-button"),
            destructive: true,
            server: String::new(),
            calls: Vec::new(),
            done: String::new(),
            forget: Some(label.to_string()),
        }
    }
}

/// What a page works with: its server's connection and latest poll.
pub struct Here<'a> {
    pub conn: &'a mut Connection,
    pub snap: Arc<Snapshot>,
    pending: &'a mut Vec<Pending>,
    confirm: &'a mut Option<Confirm>,
    /// Another page of this server to show next.
    pub go: Option<super::pages::Page>,
    /// This server's printers' default actions, kept in the settings.
    pub printer_actions: &'a mut std::collections::BTreeMap<String, crate::saved::PrinterAction>,
}

impl<'a> Here<'a> {
    pub fn new(conn: &'a mut Connection, snap: Arc<Snapshot>, pending: &'a mut Vec<Pending>, confirm: &'a mut Option<Confirm>, printer_actions: &'a mut std::collections::BTreeMap<String, crate::saved::PrinterAction>) -> Here<'a> {
        Here { conn, snap, pending, confirm, go: None, printer_actions }
    }

    /// Make a change now; a note says how it went.
    pub fn change(&mut self, done: impl Into<String>, method: &str, params: Value) {
        let id = self.conn.ask(method, params, Purpose::Change);
        self.pending.push(Pending { server: self.conn.label.clone(), id, label: done.into() });
    }

    /// Whether this server's changes are all answered and no question
    /// about one is open: when a page can read again what they changed.
    pub fn settled(&self) -> bool {
        self.confirm.is_none() && !self.pending.iter().any(|p| p.server == self.conn.label)
    }

    /// Ask before a change.
    pub fn confirm(&mut self, title: &str, text: String, button: &str, destructive: bool, done: String, calls: Vec<(&str, Value)>) {
        *self.confirm = Some(Confirm {
            title: title.into(),
            text,
            button: button.into(),
            destructive,
            server: self.conn.label.clone(),
            calls: calls.into_iter().map(|(m, p)| (m.to_string(), p)).collect(),
            done,
            forget: None,
        });
    }

    pub fn allowed(&self, method: &str) -> Allowed {
        self.conn.can(method)
    }

    pub fn may(&self, method: &str) -> bool {
        self.allowed(method) == Allowed::Yes
    }

    /// Whether a change is waiting on this server.
    pub fn busy(&self) -> bool {
        self.pending.iter().any(|p| p.server == self.conn.label)
    }

    /// A button for a method: disabled, saying why, when the token may
    /// not call it or the server does not offer it.
    pub fn button(&self, ui: &mut egui::Ui, method: &str, text: &str) -> bool {
        let allowed = self.allowed(method);
        let r = ui.add_enabled(allowed == Allowed::Yes, egui::Button::new(text));
        let r = match why_not(allowed) {
            None => r,
            Some(why) => r.on_disabled_hover_text(why),
        };
        r.clicked()
    }

    /// The same, in the accent colour (or destructive).
    pub fn primary(&self, ui: &mut egui::Ui, method: &str, text: &str, destructive: bool) -> bool {
        let allowed = self.allowed(method);
        let b = widgets::primary_button(ui, text, destructive);
        let r = ui.add_enabled(allowed == Allowed::Yes, b);
        let r = match why_not(allowed) {
            None => r,
            Some(why) => r.on_disabled_hover_text(why),
        };
        r.clicked()
    }

    pub fn scope(&self) -> Option<Scope> {
        self.snap.whoami.as_ref().map(|w| w.scope)
    }
}

/// Why a control for a method is off: the token's scope is too narrow,
/// the server is too old, or it hasn't answered yet; None when allowed.
pub fn why_not(allowed: Allowed) -> Option<String> {
    match allowed {
        Allowed::Yes => None,
        Allowed::Scope(s) => Some(t!("kit-needs-scope", scope = s.name())),
        Allowed::Missing => Some(t!("kit-too-old")),
        Allowed::Unknown => Some(t!("kit-waiting-for-server")),
    }
}

/// A read whose answer comes later, kept between frames.
pub struct Fetch<T> {
    id: Option<u64>,
    method: String,
    pub value: Option<Result<T, String>>,
    /// When the answer came.
    pub at: Option<Instant>,
}

impl<T> Default for Fetch<T> {
    fn default() -> Self {
        Fetch { id: None, method: String::new(), value: None, at: None }
    }
}

impl<T: DeserializeOwned> Fetch<T> {
    /// Ask (again).
    pub fn request(&mut self, conn: &mut Connection, method: &str, params: Value) {
        self.method = method.to_string();
        self.id = Some(conn.ask(method, params, Purpose::Query));
    }

    /// Ask for a change whose answer the page shows itself (it is in
    /// Activity like any change).
    pub fn change(&mut self, conn: &mut Connection, method: &str, params: Value) {
        self.method = method.to_string();
        self.id = Some(conn.ask(method, params, Purpose::Change));
    }

    /// Take the answer if it has come; true when it just did.
    pub fn poll(&mut self, conn: &Connection) -> bool {
        let Some(id) = self.id else { return false };
        let Some(r) = conn.answer(id) else { return false };
        self.id = None;
        self.at = Some(Instant::now());
        self.value = Some(r.map_err(|e| e.to_string()).and_then(|v| crate::model::parse(&self.method, v)));
        true
    }

    pub fn loading(&self) -> bool {
        self.id.is_some()
    }

    /// Ask when nothing was asked yet, or the answer is older than `age`.
    pub fn keep_fresh(&mut self, conn: &mut Connection, method: &str, params: Value, age: Duration) {
        self.poll(conn);
        let stale = self.at.is_none_or(|t| t.elapsed() > age);
        if !self.loading() && (self.value.is_none() || stale) {
            self.request(conn, method, params);
        }
    }

    /// Ask again at the next `keep_fresh`, and don't take an answer still
    /// on its way: it may say how things were before a change.  What is
    /// shown stays until the new answer comes.
    pub fn expire(&mut self) {
        self.id = None;
        self.at = None;
    }

    pub fn ok(&self) -> Option<&T> {
        self.value.as_ref().and_then(|r| r.as_ref().ok())
    }

    /// Show a failure, or a spinner while nothing has come; the value
    /// when it is there.
    pub fn show(&self, ui: &mut egui::Ui) -> Option<&T> {
        match &self.value {
            Some(Ok(v)) => Some(v),
            Some(Err(e)) => {
                widgets::warning(ui, e);
                None
            }
            None => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    widgets::quiet(ui, t!("kit-asking-server"));
                });
                None
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Done,
    Error,
}

/// A note in the corner: what a change did, or why it failed.
pub struct Toast {
    kind: ToastKind,
    text: String,
    at: Instant,
}

impl Toast {
    pub fn new(kind: ToastKind, text: String) -> Toast {
        Toast { kind, text, at: Instant::now() }
    }
}

/// Show the notes; each goes after a while (failures stay longer) or
/// when clicked.
pub fn toasts(ctx: &egui::Context, toasts: &mut Vec<Toast>) {
    toasts.retain(|t| t.at.elapsed() < Duration::from_secs(if t.kind == ToastKind::Error { 20 } else { 6 }));
    let over = toasts.len().saturating_sub(6);
    toasts.drain(..over);
    if toasts.is_empty() {
        return;
    }
    let mut gone = None;
    egui::Area::new(egui::Id::unique("drongo-manager-toasts")).anchor(egui::Align2::RIGHT_BOTTOM, [-16., -36.]).order(egui::Order::Foreground).show(ctx, |ui| {
        ui.set_max_width(380.);
        for (i, t) in toasts.iter().enumerate() {
            let r = egui::Frame::popup(ui.style())
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(360.);
                    ui.horizontal(|ui| {
                        let (icon, color) = match t.kind {
                            ToastKind::Done => (Icon::Check, style::ok(ui.visuals())),
                            ToastKind::Error => (Icon::Cross, style::error(ui.visuals())),
                        };
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(16., 16.), egui::Sense::hover());
                        icons::paint(ui.painter(), icon, rect.center(), 14., color);
                        ui.add(egui::Label::new(&t.text).wrap());
                    });
                })
                .response;
            // A click dismisses it; its text can still be dragged over
            // and copied.
            if clicked_in(ui, &r) {
                gone = Some(i);
            }
            ui.add_space(6.);
        }
    });
    if let Some(i) = gone {
        if i < toasts.len() {
            toasts.remove(i);
        }
    }
    ctx.request_repaint_after(Duration::from_millis(500));
}

/// The confirmation dialog; Some(true) when confirmed.
pub fn confirm_dialog(ctx: &egui::Context, c: &Confirm) -> Option<bool> {
    let mut open = true;
    let mut decision = None;
    widgets::dialog(&c.title, &mut open).default_width(400.).show(ctx, |ui| {
        ui.set_max_width(400.);
        ui.add(egui::Label::new(&c.text).wrap());
        ui.add_space(12.);
        decision = widgets::dialog_buttons(ui, &c.button, true, c.destructive);
    });
    if !open {
        return Some(false);
    }
    decision
}

/// One row of the inventory: an icon, a title, maybe a count.
pub fn nav_row(ui: &mut egui::Ui, icon: Icon, title: &str, indent: f32, selected: bool, badge: usize) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 26.), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, selected, title));
    if ui.is_rect_visible(rect) {
        let v = ui.visuals();
        let (fill, color) = if selected {
            (v.selection.bg_fill, v.selection.stroke.color)
        } else if response.hovered() {
            (v.widgets.hovered.bg_fill, v.text_color())
        } else {
            (Color32::TRANSPARENT, v.text_color())
        };
        ui.painter().rect_filled(rect, style::RADIUS, fill);
        let x = rect.left() + 8. + indent;
        icons::paint(ui.painter(), icon, egui::pos2(x + 7., rect.center().y), 14., color);
        ui.painter().text(egui::pos2(x + 22., rect.center().y), egui::Align2::LEFT_CENTER, title, egui::TextStyle::Body.resolve(ui.style()), color);
        if badge > 0 {
            badge_at(ui, egui::pos2(rect.right() - 8., rect.center().y), badge, style::error(ui.visuals()));
        }
    }
    response
}

/// A count in a filled pill, right-aligned at `at`.
pub fn badge_at(ui: &egui::Ui, at: egui::Pos2, n: usize, fill: Color32) {
    let text = n.to_string();
    let font = egui::FontId::proportional(11.);
    let galley = ui.painter().layout_no_wrap(text, font, Color32::WHITE);
    let w = (galley.size().x + 10.).max(18.);
    let r = egui::Rect::from_center_size(egui::pos2(at.x - w / 2., at.y), egui::vec2(w, 16.));
    ui.painter().rect_filled(r, 8., fill);
    ui.painter().galley(r.center() - galley.size() / 2., galley, Color32::WHITE);
}

/// A server's row in the inventory: a disclosure triangle, its lamp and
/// its name.
pub struct TreeRow {
    pub response: egui::Response,
    pub toggled: bool,
    pub clicked: bool,
}

pub fn tree_row(ui: &mut egui::Ui, expanded: bool, lamp: Option<Color32>, title: &str, selected: bool) -> TreeRow {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 26.), egui::Sense::click());
    let arrow = egui::Rect::from_min_size(rect.min, egui::vec2(22., rect.height()));
    let on_arrow = response.interact_pointer_pos().is_some_and(|p| arrow.contains(p));
    if ui.is_rect_visible(rect) {
        let v = ui.visuals();
        let (fill, color) = if selected {
            (v.selection.bg_fill, v.selection.stroke.color)
        } else if response.hovered() {
            (v.widgets.hovered.bg_fill, v.strong_text_color())
        } else {
            (Color32::TRANSPARENT, v.strong_text_color())
        };
        ui.painter().rect_filled(rect, style::RADIUS, fill);
        let c = egui::pos2(rect.left() + 11., rect.center().y);
        let pts = if expanded { vec![c + egui::vec2(-4., -2.), c + egui::vec2(4., -2.), c + egui::vec2(0., 3.)] } else { vec![c + egui::vec2(-2., -4.), c + egui::vec2(3., 0.), c + egui::vec2(-2., 4.)] };
        ui.painter().add(egui::Shape::convex_polygon(pts, style::secondary(v), egui::Stroke::NONE));
        widgets::lamp(ui.painter(), egui::pos2(rect.left() + 28., rect.center().y), lamp, style::secondary(v));
        ui.painter().text(egui::pos2(rect.left() + 38., rect.center().y), egui::Align2::LEFT_CENTER, title, egui::TextStyle::Body.resolve(ui.style()), color);
    }
    TreeRow { toggled: response.clicked() && on_arrow, clicked: response.clicked() && !on_arrow, response }
}

/// A server's lamp: green when online and well, amber with minor
/// trouble, red with major trouble or no link, unlit while connecting.
pub fn server_lamp(v: &egui::Visuals, link: &Link, worst: Option<Severity>) -> Option<Color32> {
    match (link, worst) {
        (Link::Connecting, _) => None,
        (Link::Unauthorized | Link::Unreachable(_), _) | (Link::Online, Some(Severity::Critical | Severity::Major)) => Some(style::error(v)),
        (Link::NotSetUp, _) | (Link::Online, Some(Severity::Minor | Severity::Warning)) => Some(style::amber(v)),
        (Link::Online, None) => Some(style::ok(v)),
    }
}

/// A span of seconds in the largest two units: "4 h 12 m".
pub fn duration(secs: i64) -> String {
    let s = secs.max(0);
    let (d, h, m, s) = (s / 86400, s / 3600 % 24, s / 60 % 60, s % 60);
    match (d, h, m) {
        (0, 0, 0) => t!("kit-duration-s", s = s),
        (0, 0, m) => if s == 0 { t!("kit-duration-m", m = m) } else { t!("kit-duration-m-s", m = m, s = s) },
        (0, h, m) => t!("kit-duration-h-m", h = h, m = m),
        (d, h, _) => t!("kit-duration-d-h", d = d, h = h),
    }
}

/// How long ago a Unix time was, from `now`.
pub fn ago(time: i64, now: i64) -> String {
    t!("kit-ago", span = duration(now - time))
}

/// A Unix time as "2026-12-19 21:04:11" in this computer's time zone.
pub fn stamp(time: i64) -> String {
    stamp_in(time, &jiff::tz::TimeZone::system())
}

/// A Unix time as "2026-12-19 21:04:11" in `zone`.
fn stamp_in(time: i64, zone: &jiff::tz::TimeZone) -> String {
    jiff::Timestamp::from_second(time).map(|t| t.to_zoned(zone.clone()).strftime("%Y-%m-%d %H:%M:%S").to_string()).unwrap_or_default()
}

/// A "2026-12-19 21:04:11" (seconds optional) in this computer's time
/// zone as Unix time, as `stamp` writes it; None when it is not one.
pub fn parse_stamp(text: &str) -> Option<i64> {
    parse_stamp_in(text, &jiff::tz::TimeZone::system())
}

/// `parse_stamp` in `zone`.  A time the clocks skip or repeat reads as
/// the one before the change.
fn parse_stamp_in(text: &str, zone: &jiff::tz::TimeZone) -> Option<i64> {
    let text = text.trim();
    let civil = ["%Y-%m-%d %H:%M:%S", "%Y-%m-%d %H:%M", "%Y-%m-%d"].iter().find_map(|f| match *f {
        "%Y-%m-%d" => jiff::civil::Date::strptime(f, text).ok().map(|d| d.to_datetime(jiff::civil::Time::midnight())),
        _ => jiff::civil::DateTime::strptime(f, text).ok(),
    })?;
    zone.to_ambiguous_zoned(civil).compatible().ok().map(|z| z.timestamp().as_second())
}

/// A count of bytes: "1.4 MB".
pub fn bytes(n: f64) -> String {
    let mut v = n;
    let mut u = 0;
    while v >= 1000. && u < 4 {
        v /= 1000.;
        u += 1;
    }
    let shown = if u == 0 { format!("{v:.0}") } else { format!("{v:.1}").replace('.', &t!("kit-decimal-point")) };
    match u {
        0 => t!("kit-bytes-b", n = shown),
        1 => t!("kit-bytes-kb", n = shown),
        2 => t!("kit-bytes-mb", n = shown),
        3 => t!("kit-bytes-gb", n = shown),
        _ => t!("kit-bytes-tb", n = shown),
    }
}

/// A count with thousands separated: "2,341".
/// A network number as Xerox writes it: groups of three
/// digits joined by dashes, at least two groups (1034 → "1-034",
/// 66 → "0-066"), as the Executive shows them.
pub fn xerox_number(n: u64) -> String {
    let digits = format!("{n:03}");
    let mut groups: Vec<&str> = Vec::new();
    let mut end = digits.len();
    while end > 3 {
        groups.push(digits.get(end - 3..end).unwrap_or(""));
        end -= 3;
    }
    groups.push(digits.get(..end).unwrap_or(""));
    if groups.len() == 1 {
        groups.push("0");
    }
    groups.reverse();
    groups.join("-")
}

pub fn count(n: f64) -> String {
    let whole = n.round() as i64;
    let s = whole.unsigned_abs().to_string();
    let sep = t!("kit-thousands-separator");
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push_str(&sep);
        }
        out.push(c);
    }
    if whole < 0 { format!("-{out}") } else { out }
}

/// Which column a table is sorted by, and which way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sort {
    pub column: usize,
    pub descending: bool,
}

impl Sort {
    /// Order rows by their text in the sorted column.
    pub fn apply<T>(&self, rows: &mut [T], key: impl Fn(&T, usize) -> SortKey) {
        rows.sort_by(|a, b| {
            let o = key(a, self.column).cmp(&key(b, self.column));
            if self.descending { o.reverse() } else { o }
        });
    }
}

/// What a cell sorts by.
#[derive(Clone, Debug, PartialEq)]
pub enum SortKey {
    Text(String),
    Number(f64),
}

impl Eq for SortKey {}

impl PartialOrd for SortKey {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for SortKey {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        match (self, other) {
            (SortKey::Number(a), SortKey::Number(b)) => a.total_cmp(b),
            (SortKey::Text(a), SortKey::Text(b)) => a.to_lowercase().cmp(&b.to_lowercase()),
            (SortKey::Number(_), SortKey::Text(_)) => std::cmp::Ordering::Less,
            (SortKey::Text(_), SortKey::Number(_)) => std::cmp::Ordering::Greater,
        }
    }
}

pub fn text_key(s: &str) -> SortKey {
    SortKey::Text(s.to_string())
}

/// Every table's column widths as dragged, by the table's id: what
/// `table` starts each table with, and what it notes as they are
/// dragged.  The app loads them from its settings and saves them when
/// they change.
pub fn column_widths(ctx: &egui::Context) -> BTreeMap<String, Vec<f32>> {
    ctx.data(|d| d.get_temp::<BTreeMap<String, Vec<f32>>>(widths_id())).unwrap_or_default()
}

pub fn set_column_widths(ctx: &egui::Context, widths: BTreeMap<String, Vec<f32>>) {
    ctx.data_mut(|d| d.insert_temp(widths_id(), widths));
}

fn widths_id() -> egui::Id {
    egui::Id::unique("drongo-manager-column-widths")
}

/// How a table's columns start, every one but the last (which takes the
/// rest): at the widths dragged to before; else fitted once to the rows
/// first shown; else, with no rows, an even share of `width`.  After
/// that they keep their widths whatever rows the table shows.
#[derive(Clone, Debug, PartialEq)]
enum Start {
    Widths(Vec<f32>),
    Fit,
}

fn start_widths(saved: Option<&Vec<f32>>, columns: usize, rows: usize, width: f32) -> Start {
    match saved {
        Some(w) if w.len() + 1 == columns => Start::Widths(w.clone()),
        Some(_) | None if rows > 0 => Start::Fit,
        Some(_) | None => Start::Widths(vec![(width / columns as f32).max(40.); columns.saturating_sub(1)]),
    }
}

/// A table in a well: columns that keep their widths and are resized by
/// dragging the header dividers (remembered by `id`), headers that sort,
/// striped rows, one row selectable.  `cell(row, column, ui)` draws a
/// cell.  Returns the row clicked, if any.
#[expect(clippy::too_many_arguments, reason = "a table's parts are each needed at every call, and a builder would only rename them")]
pub fn table(
    ui: &mut egui::Ui,
    id: &str,
    headers: &[&str],
    sort: Option<&mut Sort>,
    rows: usize,
    selected: Option<usize>,
    height: f32,
    mut cell: impl FnMut(usize, usize, &mut egui::Ui),
) -> Option<usize> {
    use egui_extras::{Column, TableBuilder};
    let mut clicked = None;
    let mut sort = sort;
    widgets::list_well(ui, |ui| {
        ui.push_id(id, |ui| {
            let n = headers.len();
            let ctx = ui.ctx().clone();
            let hover_id = ui.scope_id().with("hover");
            let mut all = column_widths(&ctx);
            let width = ui.available_width();
            let start = start_widths(all.get(id), n, rows, width);
            let shown_id = ui.scope_id().with("shown-widths");
            // Room between columns, so ones fitted to their text don't touch.
            const GAP: f32 = 14.;
            ui.spacing_mut().item_spacing.x = GAP;
            let mut b = TableBuilder::new(ui).striped(true).resizable(true).cell_layout(egui::Layout::left_to_right(egui::Align::Center)).max_scroll_height(height).auto_shrink([false, true]);
            for i in 0..n {
                b = b.column(match &start {
                    _ if i + 1 == n => Column::remainder().at_least(40.).clip(true).resizable(false),
                    Start::Widths(w) => Column::initial(w.get(i).copied().unwrap_or(80.)).at_least(32.).clip(true),
                    // However long its text, a column leaves room for others.
                    Start::Fit => Column::auto().at_least(32.).at_most((width * 0.7).max(32.)).clip(true),
                });
            }
            b.header(22., |mut h| {
                for (i, title) in headers.iter().enumerate() {
                    h.col(|ui| {
                        let mark = match &sort {
                            Some(s) if s.column == i => Some(s.descending),
                            Some(_) | None => None,
                        };
                        let color = style::secondary(ui.visuals());
                        let r = ui.add(egui::Label::new(RichText::new(*title).small().color(color)).sense(egui::Sense::click()));
                        if let Some(down) = mark {
                            let (rect, _) = ui.allocate_exact_size(egui::vec2(8., 8.), egui::Sense::hover());
                            let c = rect.center();
                            let pts = if down { vec![c + egui::vec2(-3.5, -2.), c + egui::vec2(3.5, -2.), c + egui::vec2(0., 2.5)] } else { vec![c + egui::vec2(-3.5, 2.), c + egui::vec2(3.5, 2.), c + egui::vec2(0., -2.5)] };
                            ui.painter().add(egui::Shape::convex_polygon(pts, color, egui::Stroke::NONE));
                        }
                        if r.clicked() {
                            if let Some(s) = sort.as_deref_mut() {
                                if s.column == i {
                                    s.descending = !s.descending;
                                } else {
                                    *s = Sort { column: i, descending: false };
                                }
                            }
                        }
                    });
                }
            })
            .body(|body| {
                // The cells sense nothing themselves, so their text can be
                // dragged over and copied; the row is chosen by a click (a
                // press and release without a drag) anywhere in it, and the
                // row under the pointer last frame is shaded here.
                // Note the widths when a drag changes them, every column
                // but the last; widths fitted to the rows are not kept.
                let now_widths: Vec<f32> = body.widths().iter().take(n.saturating_sub(1)).map(|w| w.round()).collect();
                let before = ctx.data(|d| d.get_temp::<Vec<f32>>(shown_id));
                if before.as_ref().is_some_and(|b| b != &now_widths) && ctx.input(|i| i.pointer.primary_down()) && !now_widths.is_empty() {
                    all.insert(id.to_string(), now_widths.clone());
                    set_column_widths(&ctx, all);
                }
                ctx.data_mut(|d| d.insert_temp(shown_id, now_widths));
                let was = ctx.data(|d| d.get_temp::<usize>(hover_id));
                let mut now = None;
                body.rows(24., rows, |mut row| {
                    let r = row.index();
                    row.set_selected(selected == Some(r));
                    let shade = was == Some(r) && selected != Some(r);
                    let mut over = false;
                    for c in 0..n {
                        let (_, cell_response) = row.col(|ui| {
                            if shade {
                                let rect = ui.max_rect().expand2(0.5 * egui::vec2(GAP, ui.spacing().item_spacing.y));
                                ui.painter().rect_filled(rect, 0., ui.visuals().widgets.hovered.bg_fill);
                            }
                            cell(r, c, ui);
                        });
                        over |= cell_response.contains_pointer();
                    }
                    if over {
                        now = Some(r);
                        if ctx.input(|i| i.pointer.primary_clicked()) {
                            clicked = Some(r);
                        }
                    }
                });
                ctx.data_mut(|d| match now {
                    Some(r) => { d.insert_temp(hover_id, r); }
                    None => d.remove::<usize>(hover_id),
                });
            });
        });
    });
    clicked
}

/// A line graph of one or more series over the same time span.
pub fn graph(ui: &mut egui::Ui, height: f32, series: &[(&str, Vec<(i64, f64)>)], fmt: &dyn Fn(f64) -> String) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), egui::Sense::hover());
    let p = ui.painter_at(rect);
    let v = ui.visuals();
    let t0 = series.iter().flat_map(|(_, s)| s.first().map(|x| x.0)).min();
    let t1 = series.iter().flat_map(|(_, s)| s.last().map(|x| x.0)).max();
    let max = series.iter().flat_map(|(_, s)| s.iter().map(|x| x.1)).fold(0., f64::max);
    let hl = style::hairline(v);
    p.hline(rect.x_range(), rect.bottom() - 0.5, hl);
    p.hline(rect.x_range(), rect.center().y, egui::Stroke::new(hl.width, hl.color.gamma_multiply(0.6)));
    let (Some(t0), Some(t1)) = (t0, t1) else {
        p.text(rect.center(), egui::Align2::CENTER_CENTER, t!("kit-collecting"), egui::FontId::proportional(11.), style::secondary(v));
        return;
    };
    let span = (t1 - t0).max(1) as f32;
    let top = if max <= 0. { 1. } else { max };
    // The top line is for the highest value, above the lines.
    let room = rect.height() - 16.;
    let at = |t: i64, y: f64| egui::pos2(rect.left() + (t - t0) as f32 / span * rect.width(), rect.bottom() - 2. - (y / top) as f32 * room);
    for (n, (_, s)) in series.iter().enumerate() {
        let color = style::series(v, n);
        let pts: Vec<egui::Pos2> = s.iter().map(|(t, y)| at(*t, *y)).collect();
        if pts.len() == 1 {
            if let Some(p0) = pts.first() {
                p.circle_filled(*p0, 2., color);
            }
        } else {
            p.add(egui::Shape::line(pts, egui::Stroke::new(1.5, color)));
        }
    }
    p.text(rect.left_top() + egui::vec2(2., 0.), egui::Align2::LEFT_TOP, fmt(max), egui::FontId::proportional(10.), style::secondary(v));
    if let Some(pos) = response.hover_pos() {
        let t = t0 + ((pos.x - rect.left()) / rect.width() * span) as i64;
        p.vline(pos.x, rect.y_range(), style::hairline(v));
        let mut lines = vec![stamp(t)];
        for (name, s) in series {
            if let Some((_, y)) = s.iter().min_by_key(|(x, _)| (x - t).abs()) {
                lines.push(format!("{name}: {}", fmt(*y)));
            }
        }
        response.on_hover_text_at_pointer(lines.join("\n"));
    }
}

/// A bar from 0 to 1, as a drawer's fill.
pub fn meter(ui: &mut egui::Ui, width: f32, fill: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 6.), egui::Sense::hover());
    let v = ui.visuals();
    ui.painter().rect_filled(rect, 3., style::hairline(v).color);
    let f = fill.clamp(0., 1.);
    let color = if f >= 0.9 { style::error(v) } else if f >= 0.75 { style::amber(v) } else { style::accent(v) };
    let done = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width() * f, rect.height()));
    ui.painter().rect_filled(done, 3., color);
}

/// A lamp and a word: a service's or a switch's state.
pub fn state(ui: &mut egui::Ui, lit: Option<Color32>, text: &str) {
    ui.horizontal(|ui| {
        lamp(ui, lit);
        ui.label(text);
    });
}

/// A row of a list with a lamp, a name and a quiet line under it.
pub fn two_line_row(ui: &mut egui::Ui, selected: bool, lit: Option<Color32>, name: &str, line: &str) -> egui::Response {
    let r = ui.add(egui::Button::selectable(selected, "").min_size(egui::vec2(ui.available_width(), 40.)));
    let v = ui.visuals();
    let (p, middle) = (ui.painter().with_clip_rect(r.rect.intersect(ui.clip_rect())), r.rect.left_center());
    widgets::lamp(&p, middle + egui::vec2(12., -8.), lit, style::secondary(v));
    p.text(middle + egui::vec2(24., -8.), egui::Align2::LEFT_CENTER, name, egui::TextStyle::Body.resolve(ui.style()), v.strong_text_color());
    p.text(middle + egui::vec2(24., 8.), egui::Align2::LEFT_CENTER, line, egui::FontId::proportional(11.), style::secondary(v));
    r
}

/// Whether a click landed anywhere in `area` (a card already drawn),
/// for choosing the card.  Unlike a click sense laid over the card, it
/// leaves the buttons, menus and text inside it working.
pub fn clicked_in(ui: &egui::Ui, area: &egui::Response) -> bool {
    area.contains_pointer() && ui.input(|i| i.pointer.primary_clicked())
}

/// A figure on a tile: a label, a big value, a note when there is
/// something to say, and a colour when it needs attention.
#[derive(Clone, Debug, Default)]
pub struct Figure {
    label: String,
    value: String,
    note: String,
    color: Option<Color32>,
    opens: bool,
}

impl Figure {
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Figure {
        Figure { label: label.into(), value: value.into(), ..Figure::default() }
    }
    pub fn note(mut self, note: impl Into<String>) -> Figure {
        self.note = note.into();
        self
    }
    pub fn color(mut self, color: Option<Color32>) -> Figure {
        self.color = color;
        self
    }
    /// A click on it opens something (`figures` says which was clicked).
    pub fn opens(mut self) -> Figure {
        self.opens = true;
        self
    }
}

/// A row of figures, level with each other: they have room for a note
/// only if one of them has a note.  Returns the one clicked.
pub fn figures(ui: &mut egui::Ui, items: &[Figure]) -> Option<usize> {
    let noted = items.iter().any(|f| !f.note.is_empty());
    let mut clicked = None;
    let gap = std::mem::replace(&mut ui.spacing_mut().item_spacing.x, style::PAD);
    ui.columns(items.len().max(1), |cols| {
        for (n, (ui, f)) in cols.iter_mut().zip(items).enumerate() {
            ui.spacing_mut().item_spacing.x = gap;
            let r = style::group_frame(ui.visuals())
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 4.;
                    widgets::quiet(ui, RichText::new(&f.label).small());
                    let color = f.color.unwrap_or(ui.visuals().strong_text_color());
                    ui.add(egui::Label::new(RichText::new(&f.value).size(22.).color(color)).truncate());
                    if noted {
                        let note = if f.note.is_empty() { " " } else { &f.note };
                        ui.add(egui::Label::new(RichText::new(note).small().color(style::secondary(ui.visuals()))).truncate());
                    }
                })
                .response;
            if f.opens && r.interact(egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                clicked = Some(n);
            }
        }
    });
    ui.spacing_mut().item_spacing.x = gap;
    ui.add_space(style::PAD - ui.spacing().item_spacing.y);
    clicked
}

/// What lamps or lines of these colours mean, for the right of a card's
/// title (a right-to-left row).  None is a hollow lamp.
pub fn legend(ui: &mut egui::Ui, items: &[(Option<Color32>, String)]) {
    ui.spacing_mut().item_spacing.x = 4.;
    for (color, text) in items.iter().rev() {
        widgets::quiet(ui, RichText::new(text).small());
        lamp(ui, *color);
        ui.add_space(4.);
    }
}

/// A lamp in a row of text.
pub fn lamp(ui: &mut egui::Ui, lit: Option<Color32>) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(egui::vec2(10., 16.), egui::Sense::hover());
    widgets::lamp(ui.painter(), rect.center(), lit, style::secondary(ui.visuals()));
    r
}

/// A card's title, with what belongs at its right.
pub fn card_title(ui: &mut egui::Ui, title: &str, right: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        widgets::title_label(ui, title);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right);
    });
    ui.add_space(4.);
}

/// A page's title, with a note beside it and buttons at the right.
pub fn header(ui: &mut egui::Ui, title: &str, note: &str, right: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).heading().color(ui.visuals().strong_text_color()));
        ui.add_space(8.);
        widgets::quiet(ui, note);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right);
    });
    ui.add_space(8.);
}

/// Tabs across a page.
pub fn tabs<T: Copy + PartialEq>(ui: &mut egui::Ui, tabs: &[(T, &str)], current: &mut T) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.;
        for &(t, title) in tabs {
            let sel = *current == t;
            if ui.add(egui::Button::selectable(sel, title).min_size(egui::vec2(0., style::CONTROL))).clicked() {
                *current = t;
            }
        }
    });
    ui.add_space(8.);
}

/// Which side of a `split` is being drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// Two areas side by side, the left `fraction` of the width; `area` is
/// called for each side in turn.
pub fn split(ui: &mut egui::Ui, fraction: f32, mut area: impl FnMut(&mut egui::Ui, Side)) {
    let w = ui.available_width();
    let gap = style::PAD;
    let lw = ((w - gap) * fraction).max(0.);
    let rw = (w - gap - lw).max(0.);
    // The room below, for a table that fills it; a scrolled page has no end.
    let h = Some(ui.available_height()).filter(|h| h.is_finite()).unwrap_or(0.);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.;
        ui.allocate_ui_with_layout(egui::vec2(lw, h), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.spacing_mut().item_spacing.x = style::GAP;
            ui.set_width(lw);
            area(ui, Side::Left);
        });
        ui.add_space(gap);
        ui.allocate_ui_with_layout(egui::vec2(rw, h), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.spacing_mut().item_spacing.x = style::GAP;
            ui.set_width(rw);
            area(ui, Side::Right);
        });
    });
    // The cards end with the space that follows them already.
    ui.add_space(-ui.spacing().item_spacing.y);
}

/// A `split` whose two sides end level: `side` is given the height to
/// fill (the taller side's need, last frame) and returns its own need, as
/// `widgets::card_at_least` does.
pub fn level_split(ui: &mut egui::Ui, id: &str, fraction: f32, mut side: impl FnMut(&mut egui::Ui, Side, f32) -> f32) {
    let row = ui.make_persistent_id(id);
    let height = ui.ctx().data(|d| d.get_temp::<f32>(row)).unwrap_or(0.);
    let mut needed = 0_f32;
    split(ui, fraction, |ui, which| needed = needed.max(side(ui, which, height)));
    if (needed - height).abs() > 0.5 {
        ui.ctx().data_mut(|d| d.insert_temp(row, needed));
        ui.ctx().request_repaint();
    }
}

/// An on/off switch; returns true when clicked (the caller flips it,
/// usually by asking the server).
pub fn switch(ui: &mut egui::Ui, on: bool, enabled: bool) -> egui::Response {
    let size = egui::vec2(30., 16.);
    let (slot, response) = ui.allocate_exact_size(egui::vec2(size.x, style::CONTROL.max(size.y)), if enabled { egui::Sense::click() } else { egui::Sense::hover() });
    let rect = egui::Rect::from_center_size(slot.center(), size);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, enabled, on, ""));
    if ui.is_rect_visible(rect) {
        let v = ui.visuals();
        let t = ui.ctx().animate_bool_responsive(response.id, on);
        let off = if response.hovered() && enabled { v.widgets.hovered.bg_fill } else { v.widgets.inactive.bg_fill };
        let fill = if on { style::accent_fill(v) } else { off };
        let fill = if enabled { fill } else { fill.gamma_multiply(0.5) };
        let stroke = if on { egui::Stroke::NONE } else { style::field_stroke(v) };
        ui.painter().rect(rect, 8., fill, stroke, egui::StrokeKind::Inside);
        let x = egui::lerp((rect.left() + 8.)..=(rect.right() - 8.), t);
        let thumb_stroke = if on { egui::Stroke::NONE } else { egui::Stroke::new(0.75, style::field_stroke(v).color) };
        ui.painter().circle(egui::pos2(x, rect.center().y), 6., Color32::WHITE, thumb_stroke);
    }
    response
}

/// A compact segmented control matching the 4-pt grid.  Returns true when changed.
pub fn segmented<T: Copy + PartialEq>(ui: &mut egui::Ui, items: &[(T, String)], current: &mut T, enabled: bool) -> bool {
    let mut changed = false;
    let v = ui.visuals().clone();
    egui::Frame::new()
        .fill(v.widgets.inactive.bg_fill)
        .stroke(style::field_stroke(&v))
        .corner_radius(style::RADIUS)
        .inner_margin(egui::Margin::same(1))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 1.;
                for (val, label) in items {
                    let sel = *current == *val;
                    let fill = if sel { v.selection.bg_fill } else { Color32::TRANSPARENT };
                    let text_col = if sel { v.selection.stroke.color } else if enabled { v.text_color() } else { v.weak_text_color() };
                    let btn = egui::Button::new(RichText::new(label).color(text_col).small())
                        .fill(fill)
                        .stroke(egui::Stroke::NONE)
                        .corner_radius(style::RADIUS.saturating_sub(1))
                        .min_size(egui::vec2(0., style::CONTROL - 4.));
                    if ui.add_enabled(enabled, btn).clicked() && !sel {
                        *current = *val;
                        changed = true;
                    }
                }
            });
        });
    changed
}

/// A filter field.
pub fn filter(ui: &mut egui::Ui, text: &mut String, hint: &str, width: f32) {
    ui.add(widgets::text_edit(text).hint_text(hint).desired_width(width));
}

/// Whether `text` matches every word of a filter.
pub fn matches(filter: &str, text: &str) -> bool {
    let t = text.to_lowercase();
    filter.to_lowercase().split_whitespace().all(|w| t.contains(w))
}

/// Rows as CSV, quoted where needed.
pub fn csv(headers: &[&str], rows: &[Vec<String>]) -> String {
    let q = |s: &str| if s.contains([',', '"', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() };
    let mut out = headers.iter().map(|h| q(h)).collect::<Vec<_>>().join(",");
    out.push('\n');
    for r in rows {
        out.push_str(&r.iter().map(|c| q(c)).collect::<Vec<_>>().join(","));
        out.push('\n');
    }
    out
}

/// What a page shows that the token may not read or the server may not
/// offer, for `unavailable`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject {
    Backups,
    Circuits,
    Executive,
    Executives,
    Files,
    Fonts,
    Mailboxes,
    Messages,
    Ports,
    Printers,
    Sessions,
    Tokens,
    Volumes,
    MonitoredServers,
    Terminal,
    Databases,
}

impl Subject {
    /// Its key in the `kit-unavailable-*` messages, which choose a whole
    /// sentence for each.
    fn key(self) -> &'static str {
        match self {
            Subject::Backups => "backups",
            Subject::Circuits => "circuits",
            Subject::Executive => "executive",
            Subject::Executives => "executives",
            Subject::Files => "files",
            Subject::Fonts => "fonts",
            Subject::Mailboxes => "mailboxes",
            Subject::Messages => "messages",
            Subject::Ports => "ports",
            Subject::Printers => "printers",
            Subject::Sessions => "sessions",
            Subject::Tokens => "tokens",
            Subject::Volumes => "volumes",
            Subject::MonitoredServers => "monitored",
            Subject::Terminal => "terminal",
            Subject::Databases => "databases",
        }
    }
}

/// A note that a part is missing: the token may not read it, or the
/// server does not offer it.
pub fn unavailable(ui: &mut egui::Ui, what: Subject, allowed: Allowed) {
    let subject = what.key();
    let why = match allowed {
        Allowed::Scope(s) => t!("kit-unavailable-scope", subject = subject, scope = s.name()),
        Allowed::Missing => t!("kit-unavailable-old", subject = subject),
        Allowed::Yes | Allowed::Unknown => t!("kit-unavailable-none", subject = subject),
    };
    widgets::hint(ui, &why);
}

#[cfg(test)]
mod tests {
    /// A card holding a button, drawn for one frame with `events`: whether
    /// the button and the card each saw a click.
    fn card_with_a_button(ctx: &egui::Context, events: Vec<egui::Event>) -> (bool, bool) {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400., 300.))), events, ..Default::default() };
        let mut got = (false, false);
        let mut out = ctx.run_ui(input, |ui| {
            let card = egui::Frame::new().inner_margin(20.).show(ui, |ui| ui.button("Stop Printing").clicked());
            got = (card.inner, super::clicked_in(ui, &card.response));
        });
        out.textures_delta.clear();
        got
    }

    #[test]
    fn a_card_chosen_by_a_click_still_lets_its_buttons_be_clicked() {
        let ctx = egui::Context::default();
        let at = egui::pos2(40., 30.);
        card_with_a_button(&ctx, vec![]);
        card_with_a_button(&ctx, vec![egui::Event::PointerMoved(at)]);
        card_with_a_button(&ctx, vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE }]);
        let (button, card) = card_with_a_button(&ctx, vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE }]);
        assert!(button, "the button inside the card gets the click");
        assert!(card, "the card is chosen too");
    }

    #[test]
    fn boot_file_numbers_are_typed_in_hex_or_octal_and_shown_in_both() {
        for typed in ["0xAA000200", "AA000200H", "aa000200h", "25200001000B", "025200001000", "25200001000b"] {
            assert_eq!(super::parse_boot_number(typed), Ok(0xAA00_0200), "{typed}");
        }
        assert!(super::parse_boot_number("25200001000").unwrap_err().contains("End a hexadecimal number with H"), "bare digits are ambiguous");
        assert!(super::parse_boot_number("AA00020B").is_err(), "B ends octal, and A is no octal digit");
        assert!(super::parse_boot_number("1FFFFFFFFFFFFH").is_err(), "more than 48 bits");
        assert_eq!(super::boot_number(0xAA00_0200), "AA000200H (25200001000B)");
    }

    #[test]
    fn numbers_are_written_in_xerox_groups_as_the_executive_writes_them() {
        assert_eq!(super::xerox_number(1034), "1-034");
        assert_eq!(super::xerox_number(66), "0-066");
        assert_eq!(super::xerox_number(4_294_967_294), "4-294-967-294");
        assert_eq!(super::xerox_number(1), "0-001");
    }

    #[test]
    fn times_show_and_read_in_the_computers_time_zone_not_gmt() {
        let new_york = jiff::tz::TimeZone::posix("EST5EDT,M3.2.0,M11.1.0").expect("a POSIX zone");
        // 2026-12-20 02:04:11 GMT is the evening before in New York.
        assert_eq!(super::stamp_in(1_797_732_251, &new_york), "2026-12-19 21:04:11");
        assert_eq!(super::parse_stamp_in("2026-12-19 21:04:11", &new_york), Some(1_797_732_251));
        // Summer time: four hours behind.
        assert_eq!(super::stamp_in(1_781_910_000, &new_york), "2026-06-19 19:00:00");
    }

    #[test]
    fn a_time_typed_as_shown_reads_back_and_a_wrong_one_does_not() {
        for t in [0, 951_782_400, 1_797_721_451, -2_177_452_800] {
            assert_eq!(super::parse_stamp(&super::stamp(t)), Some(t), "{}", super::stamp(t));
        }
        assert_eq!(super::parse_stamp("2026-12-19"), super::parse_stamp("2026-12-19 00:00:00"));
        for bad in ["2026-13-01 00:00", "2026-02-30 00:00", "yesterday", "2026-12-19 25:00"] {
            assert_eq!(super::parse_stamp(bad), None, "{bad}");
        }
    }

    use super::*;

    /// Rule: a table's columns start at the widths dragged to before,
    /// else fitted once to its rows, else an even share.
    #[test]
    fn a_tables_columns_start_at_their_saved_widths_or_an_even_share() {
        assert_eq!(start_widths(None, 4, 0, 400.), Start::Widths(vec![100., 100., 100.]));
        assert_eq!(start_widths(None, 4, 5, 400.), Start::Fit, "fitted once to the rows first shown");
        assert_eq!(start_widths(Some(&vec![150., 90.]), 3, 5, 400.), Start::Widths(vec![150., 90.]));
        assert_eq!(start_widths(Some(&vec![150.]), 3, 5, 400.), Start::Fit, "widths saved for other columns are not used");
    }

    #[test]
    fn times_and_sizes_read_as_people_say_them() {
        assert_eq!(duration(5), "5 s");
        assert_eq!(duration(125), "2 m 5 s");
        assert_eq!(duration(4 * 3600 + 12 * 60 + 9), "4 h 12 m");
        assert_eq!(duration(2 * 86400 + 3 * 3600), "2 d 3 h");
        assert_eq!(bytes(999.), "999 B");
        assert_eq!(bytes(1_400_000.), "1.4 MB");
        assert_eq!(count(2341.), "2,341");
        assert_eq!(count(-1_000_000.), "-1,000,000");
        assert_eq!(stamp_in(0, &jiff::tz::TimeZone::UTC), "1970-01-01 00:00:00");
        assert_eq!(stamp_in(1_797_714_174, &jiff::tz::TimeZone::UTC), "2026-12-19 21:02:54");
    }

    #[test]
    fn csv_quotes_only_what_needs_it() {
        assert_eq!(csv(&["a", "b"], &[vec!["x,y".into(), "say \"hi\"".into()]]), "a,b\n\"x,y\",\"say \"\"hi\"\"\"\n");
    }

    #[test]
    fn numbers_sort_before_text_and_numerically() {
        let mut v = vec![SortKey::Text("b".into()), SortKey::Number(10.), SortKey::Number(9.), SortKey::Text("A".into())];
        v.sort();
        assert_eq!(v, vec![SortKey::Number(9.), SortKey::Number(10.), SortKey::Text("A".into()), SortKey::Text("b".into())]);
    }

    #[test]
    fn a_filter_matches_every_word_in_any_order_and_case() {
        assert!(matches("ames alice", "Alice Ames:PARC:Xerox"));
        assert!(!matches("bob", "Alice Ames"));
        assert!(matches("", "anything"));
    }
}

/// The most a file sent through the API may hold, as Drongo caps it.
pub const MAX_PAYLOAD: u64 = 16 << 20;

/// Files of this computer picked in the system's own file picker; none
/// if it was cancelled.
pub fn pick_files(title: &str) -> Vec<std::path::PathBuf> {
    rfd::FileDialog::new().set_title(title).pick_files().unwrap_or_default()
}

/// Folders picked in the system's file picker, and every file inside
/// them (folders within included, hidden files and CD directory tables
/// left out), in name order.
pub fn pick_folder_files(title: &str) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for dir in rfd::FileDialog::new().set_title(title).pick_folders().unwrap_or_default() {
        files_in(&dir, 0, &mut out);
    }
    out
}

fn files_in(dir: &std::path::Path, depth: usize, out: &mut Vec<std::path::PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if super::pages::browse::is_clutter(&name) || name.eq_ignore_ascii_case("YMTRANS.TBL") || name.eq_ignore_ascii_case("TRANS.TBL") {
            continue;
        }
        if p.is_dir() {
            if depth < 16 {
                files_in(&p, depth + 1, out);
            }
        } else if out.len() < 10_000 {
            out.push(p);
        }
    }
}

/// A file's name, without its folder.
pub fn file_name(path: &std::path::Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// One call of a `Batch`: a method and its parameters, with a file of this
/// computer read into `data` (base64) when it is sent.
#[derive(Clone, Debug)]
pub struct Job {
    /// What it is about, for the summary ("Elite.Printwheel").
    pub label: String,
    pub method: &'static str,
    pub params: Value,
    pub file: Option<std::path::PathBuf>,
}

/// Calls made one after another (files sent to a server), with progress
/// shown on the page and one summary at the end instead of a note each.
/// Each is still a change, listed in Activity.
#[derive(Debug, Default)]
pub struct Batch {
    /// "Installing fonts", "Adding boot files".
    title: String,
    waiting: std::collections::VecDeque<Job>,
    out: Option<(u64, Job)>,
    total: usize,
    done: Vec<(Job, Value)>,
    failed: Vec<(String, String)>,
    finished: bool,
}

impl Batch {
    pub fn new(title: &str, jobs: Vec<Job>) -> Batch {
        Batch { title: title.into(), total: jobs.len(), waiting: jobs.into(), ..Batch::default() }
    }

    pub fn running(&self) -> bool {
        !self.finished && self.total > 0
    }

    /// Take an answer in and send the next call; true when the last one
    /// has just been answered.
    pub fn pump(&mut self, conn: &mut Connection) -> bool {
        if self.finished || self.total == 0 {
            return false;
        }
        if let Some((id, _)) = &self.out {
            let Some(r) = conn.answer(*id) else { return false };
            if let Some((_, job)) = self.out.take() {
                match r {
                    Ok(v) => self.done.push((job, v)),
                    Err(e) => self.failed.push((job.label, e.to_string())),
                }
            }
        }
        while let Some(mut job) = self.waiting.pop_front() {
            if let Some(path) = &job.file {
                match read_file(path) {
                    Ok(b) => {
                        if let Some(o) = job.params.as_object_mut() {
                            o.insert("data".into(), Value::String(crate::base64::encode(&b)));
                        }
                    }
                    Err(e) => {
                        self.failed.push((job.label, e));
                        continue;
                    }
                }
            }
            let id = conn.ask(job.method, job.params.clone(), Purpose::Change);
            // The file's bytes need not stay in memory while it goes.
            if let Some(o) = job.params.as_object_mut() {
                o.remove("data");
            }
            self.out = Some((id, job));
            return false;
        }
        self.finished = true;
        true
    }

    /// The answers of the calls that went through, with their jobs.
    pub fn answers(&self) -> &[(Job, Value)] {
        &self.done
    }

    /// Progress while it runs; the summary and what failed when it is
    /// done, until dismissed.  Returns true when dismissed.
    pub fn show(&self, ui: &mut egui::Ui, done_text: &str) -> bool {
        if self.total == 0 {
            return false;
        }
        let mut dismissed = false;
        widgets::card(ui, "", |ui| {
            if !self.finished {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(t!("kit-batch-progress", title = self.title, at = self.done.len() + self.failed.len() + 1, total = self.total));
                });
                return;
            }
            ui.horizontal(|ui| {
                ui.label(RichText::new(done_text).strong());
                if ui.button(t!("kit-dismiss")).clicked() {
                    dismissed = true;
                }
            });
            if !self.failed.is_empty() {
                widgets::warning(ui, &t!("kit-batch-failed", failed = self.failed.len(), total = self.total));
                egui::ScrollArea::vertical().max_height(160.).id_salt("batch-failed").show(ui, |ui| {
                    for (what, why) in &self.failed {
                        ui.label(t!("kit-batch-failure", what = what, why = why));
                    }
                });
            }
        });
        dismissed
    }

    /// How many went through.
    pub fn succeeded(&self) -> usize {
        self.done.len()
    }
}

/// A boot file number as typed: hexadecimal as `0xAA000200` or
/// `AA000200H`, octal as `25200001000B` or `025200001000`.
pub fn parse_boot_number(text: &str) -> Result<u64, String> {
    let t = text.trim().replace(['_', ' '], "");
    let hex = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")).or_else(|| t.strip_suffix(['H', 'h']));
    let octal = || t.strip_suffix(['B', 'b']).or_else(|| t.strip_prefix('0').filter(|r| !r.is_empty())).filter(|r| r.bytes().all(|b| (b'0'..=b'7').contains(&b)));
    let n = match (hex, octal()) {
        (Some(h), _) if !h.is_empty() => u64::from_str_radix(h, 16).map_err(|_| t!("kit-not-hexadecimal", text = text))?,
        (_, Some(o)) => u64::from_str_radix(o, 8).map_err(|_| t!("kit-not-octal", text = text))?,
        _ => return Err(t!("kit-number-radix")),
    };
    if n > 0xffff_ffff_ffff {
        return Err(t!("kit-number-too-big", text = text));
    }
    Ok(n)
}

/// A boot file number in both forms: `AA000200H (25200001000B)`.
pub fn boot_number(n: u64) -> String {
    format!("{n:X}H ({n:o}B)")
}

/// A file of this computer to send to a server, or why it cannot be sent.
pub fn read_file(path: &std::path::Path) -> Result<Vec<u8>, String> {
    let shown = path.display();
    let meta = std::fs::metadata(path).map_err(|e| t!("kit-cannot-read", file = shown.to_string(), error = e.to_string()))?;
    if meta.len() > MAX_PAYLOAD {
        return Err(t!("kit-file-too-big", file = shown.to_string(), size = bytes(meta.len() as f64), most = bytes(MAX_PAYLOAD as f64)));
    }
    std::fs::read(path).map_err(|e| t!("kit-cannot-read", file = shown.to_string(), error = e.to_string()))
}

/// Where the Save As dialog for a file from a server starts: the
/// Downloads folder, else the home folder.
pub fn downloads() -> Option<std::path::PathBuf> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(std::path::PathBuf::from)?;
    let d = home.join("Downloads");
    Some(if d.is_dir() { d } else { home })
}

/// Save a base64 PDF where the user picks in the system's Save As
/// dialog, named `name`.pdf to start with; returns where it went, or
/// None if the dialog was cancelled.  The dialog asks before replacing a
/// file.
pub fn save_pdf(name: &str, data: &str) -> Result<Option<std::path::PathBuf>, String> {
    let stem = name.strip_suffix(".pdf").unwrap_or(name);
    let safe: String = stem.chars().map(|c| if c.is_alphanumeric() || " .-_()!".contains(c) { c } else { '_' }).collect();
    let mut dialog = rfd::FileDialog::new().set_title(t!("kit-save-pdf-title")).set_file_name(format!("{}.pdf", safe.trim())).add_filter(t!("kit-pdf-filter"), &["pdf"]);
    if let Some(dir) = downloads() {
        dialog = dialog.set_directory(dir);
    }
    let Some(path) = dialog.save_file() else {
        return Ok(None);
    };
    let bytes = crate::base64::decode(data).ok_or_else(|| t!("kit-damaged-file"))?;
    std::fs::write(&path, bytes).map(|()| Some(path)).map_err(|e| t!("kit-cannot-write", error = e.to_string()))
}

/// Save base64 `data` as `name` in `dir`, never over a file already
/// there (a second copy is "name (1).ext"); returns where it went.
pub fn save_in(dir: &std::path::Path, name: &str, data: &str) -> Result<std::path::PathBuf, String> {
    let bytes = crate::base64::decode(data).ok_or_else(|| t!("kit-damaged-file"))?;
    let (path, mut f) = create_new(dir, name)?;
    use std::io::Write;
    f.write_all(&bytes).map(|()| path).map_err(|e| t!("kit-cannot-write", error = e.to_string()))
}

/// A new file in `dir` named after `name`, made safe for any computer:
/// "name (1).ext" and on when the name is taken.
pub fn create_new(dir: &std::path::Path, name: &str) -> Result<(std::path::PathBuf, std::fs::File), String> {
    let safe: String = name.chars().map(|c| if c.is_alphanumeric() || " .-_()!".contains(c) { c } else { '_' }).collect();
    let safe = match safe.trim().trim_start_matches('.') {
        "" => "file".to_string(),
        s => s.to_string(),
    };
    let (stem, ext) = match safe.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (safe.clone(), String::new()),
    };
    for n in 0..1000 {
        let file = if n == 0 { format!("{stem}{ext}") } else { format!("{stem} ({n}){ext}") };
        let path = dir.join(file);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(f) => return Ok((path, f)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(t!("kit-cannot-save-in", folder = dir.display().to_string(), error = e.to_string())),
        }
    }
    Err(t!("kit-too-many-copies", file = format!("{stem}{ext}"), folder = dir.display().to_string()))
}
