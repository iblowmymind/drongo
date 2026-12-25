//! What the pages share: the page context (`Here`), calls whose answers
//! come later (`Fetch`), confirmations, notes in the corner, tables,
//! graphs and the words for times and sizes.

use super::entries::Finder;
use super::icons::{self, Icon};
use super::{style, widgets};
use crate::alarms::{Alarm, Severity};
use crate::fleet::{Allowed, Connection, Link, Snapshot};
use crate::model::Scope;
use eframe::egui::{self, Color32, RichText};
use serde::de::DeserializeOwned;
use std::collections::BTreeMap;
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;
use crate::host::{self, Instant};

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

/// Where a server's page sends the person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Go {
    /// Another page of this server.
    Page(super::pages::Page),
    /// This server's event log, showing one source.
    Log(String),
    /// Every server's alarms.
    Alarms,
    /// The Clearinghouse page, adding the workstation with this processor
    /// number.
    AddWorkstation(String),
}

/// Settings that pages change.
#[derive(Clone, PartialEq)]
pub struct Kept {
    /// The Clearinghouse searches.
    pub searches: Vec<crate::saved::Search>,
    /// How files leave a volume for this computer.
    pub save_as: crate::model::FileFormat,
}

/// What a page works with: its server's connection and latest poll.
pub struct Here<'a> {
    pub conn: &'a mut Connection,
    pub snap: Arc<Snapshot>,
    pending: &'a mut Vec<Pending>,
    confirm: &'a mut Option<Confirm>,
    /// Where to go next.
    pub go: Option<Go>,
    /// This server's open alarms, worst first.
    pub alarms: Vec<Alarm>,
    /// What the page says in the status bar.
    pub status: Vec<String>,
    /// Notes to show: what was done, or what went wrong.
    pub notes: Vec<Result<String, String>>,
    /// This server's printers' default actions, kept in the settings.
    pub printer_actions: &'a mut BTreeMap<String, crate::saved::PrinterAction>,
    /// What is kept in the settings for every server.
    pub kept: &'a mut Kept,
    /// What the fields for a Clearinghouse name offer.
    pub finder: &'a mut Finder,
}

impl<'a> Here<'a> {
    #[expect(clippy::too_many_arguments, reason = "each is a different part of the window lent for one frame")]
    pub fn new(conn: &'a mut Connection, snap: Arc<Snapshot>, pending: &'a mut Vec<Pending>, confirm: &'a mut Option<Confirm>, printer_actions: &'a mut BTreeMap<String, crate::saved::PrinterAction>, kept: &'a mut Kept, finder: &'a mut Finder, alarms: Vec<Alarm>) -> Here<'a> {
        Here { conn, snap, pending, confirm, go: None, alarms, status: Vec::new(), notes: Vec::new(), printer_actions, kept, finder }
    }

    /// Make a change now; a note says how it went.
    pub fn change(&mut self, done: impl Into<String>, method: &str, params: Value) {
        let label = done.into();
        let id = self.conn.change(label.clone(), method, params);
        self.pending.push(Pending { server: self.conn.label.clone(), id, label });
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

    /// Whether a question is on screen, waiting for its answer.
    pub fn confirming(&self) -> bool {
        self.confirm.is_some()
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

    /// A button for a method: disabled, saying why, when the person may
    /// not call it or the server does not offer it.
    pub fn button(&self, ui: &mut egui::Ui, method: &str, text: &str) -> bool {
        button(ui, self.allowed(method), text)
    }

    /// The same, off unless `when`.
    pub fn button_when(&self, ui: &mut egui::Ui, when: bool, method: &str, text: &str) -> bool {
        ui.add_enabled_ui(when, |ui| self.button(ui, method, text)).inner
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

/// A button for a method that is `allowed` or not: see [`Here::button`].
pub fn button(ui: &mut egui::Ui, allowed: Allowed, text: &str) -> bool {
    let r = ui.add_enabled(allowed == Allowed::Yes, egui::Button::new(text));
    let r = match why_not(allowed) {
        None => r,
        Some(why) => r.on_disabled_hover_text(why),
    };
    r.clicked()
}

/// Settings being edited in a pane, beside the server's.
#[derive(Default)]
pub struct Draft<T> {
    /// What the settings are of (a port's name, a circuit's number).
    key: String,
    server: T,
    pub now: T,
    /// The server's when these were sent to it, and what was sent.
    sent: Option<(T, T)>,
}

impl<T: Clone + PartialEq> Draft<T> {
    /// Show the settings of `key`, now `server`: what is being edited
    /// stays, unless they are of something else.
    pub fn follow(&mut self, key: &str, server: T) {
        // The server may write what it was sent another way.
        let taken = self.sent.as_ref().is_some_and(|(was, sent)| *was != server && *sent == self.now);
        if self.key != key || !self.changed() || taken {
            self.now = server.clone();
        }
        if taken || self.key != key {
            self.sent = None;
        }
        self.server = server;
        key.clone_into(&mut self.key);
    }

    pub fn changed(&self) -> bool {
        self.now != self.server
    }

    /// Revert and Save, for the right of a band; true to save.
    pub fn buttons(&mut self, ui: &mut egui::Ui, can_save: bool) -> bool {
        match super::frame::revert_save(ui, self.changed(), can_save) {
            Some(super::frame::Edited::Save) => {
                self.sent = Some((self.server.clone(), self.now.clone()));
                true
            }
            Some(super::frame::Edited::Revert) => {
                self.now = self.server.clone();
                false
            }
            None => false,
        }
    }
}

/// Why a control for a method is off: the person's role is too narrow,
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
        self.id = Some(conn.ask(method, params));
    }

    /// Ask for a change whose answer the page shows itself; Activity
    /// lists it as `what`.
    pub fn change(&mut self, conn: &mut Connection, what: impl Into<String>, method: &str, params: Value) {
        self.method = method.to_string();
        self.id = Some(conn.change(what, method, params));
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

/// The files of a folder, each once: a path means the newest version.
pub fn newest(list: &[crate::model::FileEntry]) -> Vec<crate::model::FileEntry> {
    list.iter().filter(|e| e.is_directory || !list.iter().any(|x| !x.is_directory && x.name == e.name && x.version > e.version)).cloned().collect()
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

/// A server's lamp: green when online and well, amber with minor
/// trouble, red with major trouble or no link, unlit while connecting or with
/// nobody logged on.
pub fn server_lamp(v: &egui::Visuals, link: &Link, worst: Option<Severity>) -> Option<Color32> {
    match (link, worst) {
        (Link::Connecting | Link::LoggedOff(_), _) => None,
        (Link::Unreachable(_), _) | (Link::Online, Some(Severity::Critical | Severity::Major)) => Some(style::error(v)),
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

/// A Unix time as "19 Dec 2026 21:04" in this computer's time zone.
pub fn day_and_time(time: i64) -> String {
    jiff::Timestamp::from_second(time).map(|t| t.to_zoned(jiff::tz::TimeZone::system()).strftime("%-d %b %Y %H:%M").to_string()).unwrap_or_default()
}

/// Call at the start of every frame.  In a browser, what is typed passes
/// through one hidden field, which is not emptied when a tap moves the focus:
/// a password field was given the name typed before it (eframe 0.37).
pub fn part_fields(ctx: &egui::Context) {
    let id = egui::Id::unique("field typed in");
    let now = ctx.memory(|m| m.focused());
    let before = ctx.data_mut(|d| d.get_temp::<Option<egui::Id>>(id)).flatten();
    if now != before {
        ctx.data_mut(|d| d.insert_temp(id, now));
        ctx.memory_mut(|m| m.interrupt_ime());
    }
}

/// A Unix time as "21:04:11" in this computer's time zone.
pub fn clock(time: i64) -> String {
    jiff::Timestamp::from_second(time).map(|t| t.to_zoned(jiff::tz::TimeZone::system()).strftime("%H:%M:%S").to_string()).unwrap_or_default()
}

/// When something was logged: the time today, the day and the time before.
pub fn moment(time: i64) -> String {
    let day = |t: i64| stamp(t).split(' ').next().map(str::to_string);
    if day(time) == day(crate::fleet::now_unix()) { clock(time) } else { t!("kit-day-and-time", day = when(time), time = clock(time)) }
}

/// When something happened: the time today, the day (and year, if it is
/// another) before that.
pub fn when(time: i64) -> String {
    let zone = jiff::tz::TimeZone::system();
    let day = |t: i64| jiff::Timestamp::from_second(t).map(|t| t.to_zoned(zone.clone()));
    let (Ok(then), Ok(now)) = (day(time), day(crate::fleet::now_unix())) else { return String::new() };
    let format = if then.date() == now.date() {
        "%H:%M"
    } else if then.year() == now.year() {
        "%-d %b"
    } else {
        "%-d %b %Y"
    };
    then.strftime(format).to_string()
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

/// A table whose columns share the width evenly until they are dragged;
/// returns the row clicked.  `Grid` gives columns their own widths.
#[expect(clippy::too_many_arguments, reason = "a table's parts are each needed at every call, and a builder would only rename them")]
pub fn table(
    ui: &mut egui::Ui,
    id: &str,
    headers: &[&str],
    sort: Option<&mut Sort>,
    rows: usize,
    selected: Option<usize>,
    height: f32,
    cell: impl FnMut(usize, usize, &mut egui::Ui),
) -> Option<usize> {
    let columns: Vec<super::grid::Col> = headers.iter().map(|h| super::grid::Col::rest(*h)).collect();
    let grid = super::grid::Grid::new(id, &columns).selected(selected).fit(height);
    let grid = match sort {
        Some(s) => grid.sort(s),
        None => grid,
    };
    grid.show(ui, rows, cell).row
}

/// The top of a graph's scale: the least 1, 2 or 5 of a power of ten
/// that `max` is under.
fn scale(max: f64) -> f64 {
    if max <= 0. {
        return 4.;
    }
    let power = 10_f64.powf(max.log10().floor());
    [1., 2., 5.].into_iter().map(|n| n * power).find(|top| *top >= max).unwrap_or(10. * power)
}

/// A line graph of one or more series over the same time span, its scale
/// at the left and the time under it.
pub fn graph(ui: &mut egui::Ui, height: f32, series: &[(&str, Vec<(i64, f64)>)], fmt: &dyn Fn(f64) -> String) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), egui::Sense::hover());
    let p = ui.painter_at(rect);
    let v = ui.visuals();
    let small = egui::TextStyle::Small.resolve(ui.style());
    let quiet = style::secondary(v);
    let t0 = series.iter().flat_map(|(_, s)| s.first().map(|x| x.0)).min();
    let t1 = series.iter().flat_map(|(_, s)| s.last().map(|x| x.0)).max();
    let (Some(t0), Some(t1)) = (t0, t1) else {
        p.text(rect.center(), egui::Align2::CENTER_CENTER, t!("kit-collecting"), small, quiet);
        return;
    };
    let top = scale(series.iter().flat_map(|(_, s)| s.iter().map(|x| x.1)).fold(0., f64::max));
    const LINES: usize = 4;
    let labels: Vec<_> = (0..=LINES).map(|n| p.layout_no_wrap(fmt(top * n as f64 / LINES as f64), small.clone(), quiet)).collect();
    let left = labels.iter().map(|g| g.size().x).fold(0., f32::max) + 8.;
    let plot = egui::Rect::from_min_max(rect.min + egui::vec2(left, 7.), rect.max - egui::vec2(2., 18.));
    for (n, g) in labels.into_iter().enumerate() {
        let y = plot.bottom() - plot.height() * n as f32 / LINES as f32;
        p.hline(plot.x_range(), y, if n == 0 { style::line(v) } else { style::hairline(v) });
        // Every other line has its value where they are close together.
        if n % 2 == 0 || plot.height() > 90. {
            p.galley(egui::pos2(plot.left() - 6. - g.size().x, y - g.size().y / 2.), g, quiet);
        }
    }
    let span = (t1 - t0).max(1) as f32;
    let times = ((plot.width() / 90.) as i64).clamp(1, 6);
    for n in 0..=times {
        let x = plot.left() + plot.width() * n as f32 / times as f32;
        let align = match n {
            0 => egui::Align2::LEFT_TOP,
            n if n == times => egui::Align2::RIGHT_TOP,
            _ => egui::Align2::CENTER_TOP,
        };
        let text = clock(t0 + (t1 - t0) * n / times);
        // Seconds matter only while the graph spans a few minutes.
        let text = if t1 - t0 > 600 { text.rsplit_once(':').map(|(t, _)| t.to_string()).unwrap_or(text) } else { text };
        p.text(egui::pos2(x, plot.bottom() + 3.), align, text, small.clone(), quiet);
    }
    let at = |t: i64, y: f64| egui::pos2(plot.left() + (t - t0) as f32 / span * plot.width(), plot.bottom() - (y / top) as f32 * plot.height());
    for (n, (_, s)) in series.iter().enumerate() {
        let color = style::series(v, n);
        let pts: Vec<egui::Pos2> = s.iter().map(|(t, y)| at(*t, *y)).collect();
        if n == 0 {
            let mut fill = egui::Mesh::default();
            for (i, pt) in pts.iter().enumerate() {
                let i = u32::try_from(i * 2).unwrap_or(0);
                fill.colored_vertex(*pt, color.gamma_multiply(0.13));
                fill.colored_vertex(egui::pos2(pt.x, plot.bottom()), color.gamma_multiply(0.13));
                if i > 0 {
                    fill.add_triangle(i - 2, i - 1, i);
                    fill.add_triangle(i - 1, i, i + 1);
                }
            }
            p.add(egui::Shape::mesh(fill));
        }
        match pts.as_slice() {
            [one] => drop(p.circle_filled(*one, 2., color)),
            _ => drop(p.add(egui::Shape::line(pts, egui::Stroke::new(1.5, color)))),
        }
    }
    if let Some(pos) = response.hover_pos().filter(|pos| plot.x_range().contains(pos.x)) {
        let t = t0 + ((pos.x - plot.left()) / plot.width() * span) as i64;
        p.vline(pos.x, plot.y_range(), style::line(v));
        let mut lines = vec![stamp(t)];
        for (name, s) in series {
            if let Some((_, y)) = s.iter().min_by_key(|(x, _)| (x - t).abs()) {
                lines.push(format!("{name}  {}", fmt(*y)));
            }
        }
        response.on_hover_text_at_pointer(lines.join("\n"));
    }
}

/// What each line of a graph is, how much it is now and, where there is
/// room, at its most.
pub fn graph_legend(ui: &mut egui::Ui, series: &[(&str, Vec<(i64, f64)>)], fmt: &dyn Fn(f64) -> String) {
    let parts: Vec<_> = series
        .iter()
        .map(|(name, s)| {
            let now = s.last().map(|(_, now)| fmt(*now)).unwrap_or_default();
            let peak = if s.is_empty() { String::new() } else { t!("kit-peak", value = fmt(s.iter().map(|x| x.1).fold(0., f64::max))) };
            let laid = |ui: &egui::Ui, text: RichText| egui::WidgetText::from(text).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body);
            let quiet = style::secondary(ui.visuals());
            (laid(ui, RichText::new(*name).color(quiet)), laid(ui, widgets::strong(ui, now).size(16.)), laid(ui, RichText::new(peak).small().color(quiet)))
        })
        .collect();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 22.), egui::Sense::hover());
    const SPACE: f32 = 6.;
    let least: f32 = parts.iter().map(|(name, now, _)| 10. + name.size().x + now.size().x + 4. * SPACE).sum();
    let peaks: f32 = parts.iter().map(|(_, _, peak)| peak.size().x + SPACE).sum();
    let with_peaks = least + peaks <= rect.width();
    let mut x = rect.left();
    for (n, (name, now, peak)) in parts.into_iter().enumerate() {
        ui.painter().rect_filled(egui::Rect::from_center_size(egui::pos2(x + 5., rect.center().y), egui::vec2(10., 3.)), 0., style::series(ui.visuals(), n));
        x += 10. + SPACE;
        // On one baseline.
        let base = rect.center().y + 5.;
        let mut put = |g: std::sync::Arc<egui::Galley>| {
            let (w, up) = (g.size().x, g.rows.first().and_then(|r| r.glyphs.first().map(|g| r.pos.y + g.pos.y)).unwrap_or(0.));
            ui.painter().galley(egui::pos2(x, base - up), g, Color32::PLACEHOLDER);
            x += w + SPACE;
        };
        put(name);
        put(now);
        if with_peaks {
            put(peak);
        }
        x += SPACE;
    }
}

/// A lamp and a word: a service's or a switch's state.
pub fn state(ui: &mut egui::Ui, lit: Option<Color32>, text: &str) {
    ui.horizontal(|ui| {
        lamp(ui, lit);
        ui.label(text);
    });
}

/// Whether a click landed anywhere in `area` (a card already drawn),
/// for choosing the card.  Unlike a click sense laid over the card, it
/// leaves the buttons, menus and text inside it working.
pub fn clicked_in(ui: &egui::Ui, area: &egui::Response) -> bool {
    area.contains_pointer() && ui.input(|i| i.pointer.primary_clicked())
}

/// A lamp in a row of text.
pub fn lamp(ui: &mut egui::Ui, lit: Option<Color32>) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(egui::vec2(10., 16.), egui::Sense::hover());
    widgets::lamp(ui.painter(), rect.center(), lit, style::secondary(ui.visuals()));
    r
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

/// A search or filter field: a magnifier, the text, and once there is any
/// a round button that clears it.
pub fn filter(ui: &mut egui::Ui, text: &mut String, hint: &str, width: f32) -> egui::Response {
    filter_as(ui, None, text, hint, width)
}

/// The same with an id of its own, for a field that is given the focus.
pub fn filter_as(ui: &mut egui::Ui, id: Option<egui::Id>, text: &mut String, hint: &str, width: f32) -> egui::Response {
    const ICON: f32 = 22.;
    let mut edit = widgets::text_edit(text).hint_text(hint).desired_width(width).margin(egui::Margin { left: ICON as i8 + 2, right: ICON as i8, top: 3, bottom: 3 });
    if let Some(id) = id {
        edit = edit.id(id);
    }
    let mut r = ui.add(edit);
    let quiet = style::secondary(ui.visuals());
    let left = egui::pos2(r.rect.left() + ICON / 2. + 2., r.rect.center().y);
    icons::paint(ui.painter(), Icon::Search, left, 12., quiet);
    if text.is_empty() || !r.enabled() {
        return r;
    }
    let at = egui::pos2(r.rect.right() - ICON / 2. - 1., r.rect.center().y);
    let clear = ui.interact(egui::Rect::from_center_size(at, egui::vec2(ICON - 4., style::CONTROL - 2.)), r.id.with("clear"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::Default);
    clear.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, t!("kit-clear")));
    let round = if clear.hovered() { ui.visuals().text_color() } else { quiet };
    ui.painter().circle_filled(at, 6.5, round);
    let cross = egui::Stroke::new(1.4_f32, style::field_fill(ui.visuals()));
    for y in [-2.3, 2.3] {
        ui.painter().line_segment([at + egui::vec2(-2.3, -y), at + egui::vec2(2.3, y)], cross);
    }
    if clear.clicked() {
        text.clear();
        r.mark_changed();
        r.request_focus();
    }
    r
}

/// What the middle of a view says when there is nothing to list in it.
pub fn nothing(ui: &mut egui::Ui, text: &str) {
    let room = ui.available_rect_before_wrap();
    let text = RichText::new(text).size(style::TITLE).color(style::secondary(ui.visuals()));
    ui.put(room, egui::Label::new(text).selectable(false));
}

/// How many of the rows of a table are ticked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ticked {
    None,
    Some,
    All,
}

impl Ticked {
    pub fn of(rows: impl Iterator<Item = bool>) -> Ticked {
        let (mut on, mut off) = (false, false);
        for ticked in rows {
            on |= ticked;
            off |= !ticked;
        }
        match (on, off) {
            (true, false) => Ticked::All,
            (true, true) => Ticked::Some,
            (false, _) => Ticked::None,
        }
    }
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

/// What a page shows that the person may not read or the server may not
/// offer, for `unavailable`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject {
    Backups,
    BootRequests,
    Circuits,
    Executive,
    Executives,
    Files,
    Mailboxes,
    Messages,
    Ports,
    Printers,
    Sessions,
    LogOns,
    Volumes,
    MonitoredServers,
    Terminal,
    Databases,
    RemoteBatch,
    Gateway,
    Monitoring,
    ArSystems,
    WebClient,
}

impl Subject {
    /// Its key in the `kit-unavailable-*` messages, which choose a whole
    /// sentence for each.
    fn key(self) -> &'static str {
        match self {
            Subject::Backups => "backups",
            Subject::BootRequests => "boot-requests",
            Subject::Circuits => "circuits",
            Subject::Executive => "executive",
            Subject::Executives => "executives",
            Subject::Files => "files",
            Subject::Mailboxes => "mailboxes",
            Subject::Messages => "messages",
            Subject::Ports => "ports",
            Subject::Printers => "printers",
            Subject::Sessions => "sessions",
            Subject::LogOns => "log-ons",
            Subject::Volumes => "volumes",
            Subject::MonitoredServers => "monitored",
            Subject::Terminal => "terminal",
            Subject::Databases => "databases",
            Subject::RemoteBatch => "remote-batch",
            Subject::Gateway => "gateway",
            Subject::Monitoring => "monitoring",
            Subject::ArSystems => "ar-systems",
            Subject::WebClient => "web-client",
        }
    }
}

/// A note that a part is missing: the person may not read it, or the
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

/// The most a file sent through the API may hold, as Drongo caps it.
pub const MAX_PAYLOAD: u64 = 16 << 20;

/// Every file inside the folders `dirs` (folders within included, hidden
/// files and CD directory tables left out), in name order.
pub fn files_under(dirs: Vec<std::path::PathBuf>) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for dir in dirs {
        files_in(&dir, 0, &mut out);
    }
    out
}

fn files_in(dir: &std::path::Path, depth: usize, out: &mut Vec<std::path::PathBuf>) {
    let Ok(rd) = host::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.filter_map(Result::ok).map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if super::pages::browse::is_clutter(&name) || name.eq_ignore_ascii_case("YMTRANS.TBL") || name.eq_ignore_ascii_case("TRANS.TBL") {
            continue;
        }
        if host::fs::is_dir(&p) {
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
    /// The file goes in parts, each saying where it is (`at`) in the whole
    /// (`size`): it may be larger than one call takes.
    pub parts: bool,
}

/// The size of a part.
const PART: usize = 8 << 20;

/// Calls made one after another (files sent to a server), with progress
/// shown on the page and one summary at the end instead of a note each.
/// Each is still a change, listed in Activity.
#[derive(Debug, Default)]
pub struct Batch {
    /// "Installing fonts", "Adding boot files".
    title: String,
    waiting: std::collections::VecDeque<Job>,
    out: Option<(u64, Job)>,
    /// What is left to send of a file that goes in parts, and how much of it
    /// went.
    rest: Option<(Vec<u8>, usize)>,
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

    pub fn finished(&self) -> bool {
        self.finished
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
                let more = self.rest.as_ref().is_some_and(|(bytes, sent)| *sent < bytes.len());
                match r {
                    Ok(_) if more => {
                        self.part(conn, job);
                        return false;
                    }
                    Ok(v) => self.done.push((job, v)),
                    Err(e) => self.failed.push((job.label, e.to_string())),
                }
                self.rest = None;
            }
        }
        while let Some(mut job) = self.waiting.pop_front() {
            if let Some(path) = &job.file {
                match if job.parts { read_whole(path) } else { read_file(path) } {
                    Ok(b) if job.parts => {
                        self.rest = Some((b, 0));
                        self.part(conn, job);
                        return false;
                    }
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
            let id = conn.change(t!("kit-batch-change", batch = &self.title, item = &job.label), job.method, job.params.clone());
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

    /// Send the next part of a file; the last one is the change.
    fn part(&mut self, conn: &mut Connection, job: Job) {
        let Some((bytes, sent)) = &mut self.rest else { return };
        let part = bytes.get(*sent..).map(|b| b.get(..PART).unwrap_or(b)).unwrap_or_default();
        let mut params = job.params.clone();
        if let Some(o) = params.as_object_mut() {
            o.extend([("at".into(), (*sent).into()), ("size".into(), bytes.len().into()), ("data".into(), crate::base64::encode(part).into())]);
        }
        *sent += part.len();
        let id = if *sent < bytes.len() { conn.ask(job.method, params) } else { conn.change(t!("kit-batch-change", batch = &self.title, item = &job.label), job.method, params) };
        self.out = Some((id, job));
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

/// Whether text is a processor number as the server takes one: six bytes
/// in hexadecimal (`00-00-AA-00-15-2D`), or a number (`2-852-132-141`,
/// `AA00152DH`).
pub fn is_processor_number(text: &str) -> bool {
    let t = text.trim();
    let bytes: Vec<&str> = t.split(['-', ':']).collect();
    if bytes.len() == 6 && bytes.iter().all(|b| b.len() == 2) {
        return bytes.iter().all(|b| b.bytes().all(|c| c.is_ascii_hexdigit()));
    }
    let n = match t.strip_suffix(['h', 'H']) {
        Some(h) => u64::from_str_radix(h, 16).ok(),
        None => {
            let mut groups = t.split('-');
            let digits = |g: &str| !g.is_empty() && g.bytes().all(|b| b.is_ascii_digit());
            (groups.next().is_some_and(digits) && groups.all(|g| g.len() == 3 && digits(g))).then(|| t.replace('-', "").parse().ok()).flatten()
        }
    };
    n.is_some_and(|n| n < 1 << 48)
}

/// A boot file number in the form its machines' manuals use: XNS in
/// hexadecimal (`AA000200H`), Pup in octal (`3425B`).
pub fn boot_number_short(xns: bool, n: u64) -> String {
    if xns { format!("{n:06X}H") } else { format!("{n:o}B") }
}

/// A boot file number in both forms: `AA000200H (25200001000B)`.
pub fn boot_number(n: u64) -> String {
    format!("{n:X}H ({n:o}B)")
}

/// A file of this computer to send to a server, or why it cannot be sent.
pub fn read_file(path: &std::path::Path) -> Result<Vec<u8>, String> {
    let shown = path.display();
    let meta = host::fs::metadata(path).map_err(|e| t!("kit-cannot-read", file = shown.to_string(), error = e.to_string()))?;
    if meta.len() > MAX_PAYLOAD {
        return Err(t!("kit-file-too-big", file = shown.to_string(), size = bytes(meta.len() as f64), most = bytes(MAX_PAYLOAD as f64)));
    }
    host::fs::read(path).map_err(|e| t!("kit-cannot-read", file = shown.to_string(), error = e.to_string()))
}

/// A file that goes to a server in parts.
fn read_whole(path: &std::path::Path) -> Result<Vec<u8>, String> {
    host::fs::read(path).map_err(|e| t!("kit-cannot-read", file = path.display().to_string(), error = e.to_string()))
}

/// Save a base64 PDF where the user picks in the system's Save As
/// dialog, named `name`.pdf to start with; returns where it went, or
/// None if the dialog was cancelled.  The dialog asks before replacing a
/// file.
pub fn save_pdf(name: &str, data: &str) -> Result<Option<std::path::PathBuf>, String> {
    let stem = name.strip_suffix(".pdf").unwrap_or(name);
    let safe: String = stem.chars().map(|c| if c.is_alphanumeric() || " .-_()!".contains(c) { c } else { '_' }).collect();
    let bytes = crate::base64::decode(data).ok_or_else(|| t!("kit-damaged-file"))?;
    host::save_as(&t!("kit-save-pdf-title"), &format!("{}.pdf", safe.trim()), (&t!("kit-pdf-filter"), &["pdf"]), &bytes).map_err(|e| t!("kit-cannot-write", error = e.to_string()))
}

/// Save base64 `data` as `name` in `dir`, never over a file already
/// there (a second copy is "name (1).ext"), last changed at `modified`
/// (seconds since 1970) when given; returns where it went.  A file that
/// can't be written whole is not left behind.
pub fn save_in(dir: &std::path::Path, name: &str, data: &str, modified: Option<i64>) -> Result<std::path::PathBuf, String> {
    save_bytes(dir, name, &crate::base64::decode(data).ok_or_else(|| t!("kit-damaged-file"))?, modified)
}

/// `save_in` for bytes.
pub fn save_bytes(dir: &std::path::Path, name: &str, bytes: &[u8], modified: Option<i64>) -> Result<std::path::PathBuf, String> {
    let time = modified.and_then(|t| u64::try_from(t).ok()).map(|t| host::UNIX_EPOCH + Duration::from_secs(t));
    write_new(dir, &safe_name(name), |f| {
        std::io::Write::write_all(f, bytes)?;
        time.map_or(Ok(()), |t| f.set_modified(t))
    })
    .map_err(|e| match e {
        NotWritten::Refused(why) => why,
        NotWritten::Broken(e) => t!("kit-cannot-write", error = e.to_string()),
    })
}

/// Why a new file is not there.
pub enum NotWritten {
    /// It could not be made, as this sentence says.
    Refused(String),
    /// It could not be filled, and was taken away again.
    Broken(std::io::Error),
}

/// Make the file `name` in `dir` (`create_new`) and fill it.
pub fn write_new(dir: &std::path::Path, name: &str, fill: impl FnOnce(&mut host::fs::File) -> std::io::Result<()>) -> Result<std::path::PathBuf, NotWritten> {
    let (path, mut f) = create_new(dir, name).map_err(NotWritten::Refused)?;
    match fill(&mut f) {
        Ok(()) => Ok(path),
        Err(e) => {
            drop(f);
            let _ = host::fs::remove_file(&path);
            Err(NotWritten::Broken(e))
        }
    }
}

/// A name from a server as a file name for this computer: what no system
/// (or only some) takes in a name is an underscore.
pub fn safe_name(name: &str) -> String {
    let safe: String = name.chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { '_' } else { c }).collect();
    match safe.trim().trim_start_matches('.') {
        "" => "file".to_string(),
        s => s.to_string(),
    }
}

/// `name`, or the `n`th name to try when it is taken: "name (1).ext" and
/// on.
pub fn nth_name(name: &str, n: u32) -> String {
    match name.rsplit_once('.') {
        _ if n == 0 => name.to_string(),
        Some((stem, ext)) if !stem.is_empty() => format!("{stem} ({n}).{ext}"),
        Some(_) | None => format!("{name} ({n})"),
    }
}

/// A new file in `dir` called `name`, or the first `nth_name` not taken.
pub fn create_new(dir: &std::path::Path, name: &str) -> Result<(std::path::PathBuf, host::fs::File), String> {
    for n in 0..1000 {
        let path = dir.join(nth_name(name, n));
        match host::fs::File::create_new(&path) {
            Ok(f) => return Ok((path, f)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(t!("kit-cannot-save-in", folder = dir.display().to_string(), error = e.to_string())),
        }
    }
    Err(t!("kit-too-many-copies", file = name, folder = dir.display().to_string()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_processor_number_is_one_here_when_the_server_takes_it() {
        for typed in ["00-00-AA-00-15-2D", "00:00:aa:00:15:2d", "2-852-132-141", "2852132141", " AA00152DH ", "0", "", "-", "2-85-132", "2-+52-132", "+5", "00-00-AA-00-15-2G", "00-00-AA-00-15-+D", "00-00-AA-00-15", "281474976710655", "281474976710656", "the lab's"] {
            assert_eq!(super::is_processor_number(typed), drongo::prefix::profile::parse_processor(typed).is_some(), "{typed:?}");
        }
    }

    #[test]
    fn a_file_with_versions_is_offered_once() {
        let file = |name: &str, version: u32, directory: bool| serde_json::json!({"name": name, "version": version, "isDirectory": directory});
        let list: Vec<crate::model::FileEntry> = crate::model::parse("fs.browse", serde_json::json!([file("a", 1, false), file("a", 2, false), file("b", 1, false), file("a", 1, true)])).unwrap_or_default();
        let shown: Vec<(String, bool)> = super::newest(&list).into_iter().map(|e| (e.name, e.is_directory)).collect();
        assert_eq!(shown, [("a".into(), false), ("b".into(), false), ("a".into(), true)]);
    }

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
    fn an_edit_stays_while_the_server_is_read_again_and_goes_with_another_object() {
        let mut d = Draft::default();
        d.follow("a", 1);
        d.follow("a", 2);
        assert_eq!((d.now, d.changed()), (2, false), "nothing was edited, so it follows the server");
        d.now = 9;
        d.follow("a", 3);
        assert_eq!((d.now, d.changed()), (9, true));
        d.follow("b", 4);
        assert_eq!((d.now, d.changed()), (4, false));
    }

    #[test]
    fn what_was_saved_gives_way_to_how_the_server_wrote_it() {
        let mut d = Draft::default();
        d.follow("a", "Staff");
        d.now = "Clerks";
        d.sent = Some(("Staff", "Clerks"));
        d.follow("a", "Staff");
        assert!(d.changed(), "the server has not taken it yet");
        d.follow("a", "Clerks:PARC:Xerox");
        assert_eq!((d.now, d.changed()), ("Clerks:PARC:Xerox", false));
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
