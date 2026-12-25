//! The fleet at a glance: the open alarms, the traffic and every
//! server's services.

use super::super::grid::{Col, Grid};
use super::super::kit::{self, Sort};
use super::super::{frame, style, widgets, Managed, View};
use super::services::Health;
use super::Page;
use crate::alarms::{Alarm, Book};
use crate::fleet::{now_unix, Link};
use eframe::egui::{self, RichText};

/// How far back the trends reach.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Span {
    Minutes15,
    #[default]
    Hour,
}

impl Span {
    fn secs(self) -> i64 {
        match self {
            Span::Minutes15 => 900,
            Span::Hour => 3600,
        }
    }
    fn text(self) -> String {
        match self {
            Span::Minutes15 => t!("dashboard-span-15-minutes"),
            Span::Hour => t!("dashboard-span-hour"),
        }
    }
}

#[derive(Default)]
pub struct State {
    span: Span,
    /// The domain shown, as "PARC:Xerox"; empty is every one.
    domain: String,
    /// By trouble first until a heading is clicked.
    sort: Option<Sort>,
}

/// The services the table shows, in order, by the servers' own acronyms.
const COLUMNS: [&str; 9] = ["CHS", "FS", "PS", "MS", "ECS", "BS", "IRS", "TS", "PUP"];

/// A server's domain and organization ("PARC:Xerox"), empty until known.
pub fn domain_of(m: &Managed) -> String {
    let (_, domain, organization) = m.place();
    if domain.is_empty() { String::new() } else { format!("{domain}:{organization}") }
}

/// A choice among the servers' domains; empty is every one.
pub fn domain_choice(ui: &mut egui::Ui, servers: &[Managed], domain: &mut String) {
    let mut domains: Vec<String> = servers.iter().map(domain_of).filter(|d| !d.is_empty()).collect();
    domains.sort();
    domains.dedup();
    if !domains.contains(domain) {
        domain.clear();
    }
    let mut all = vec![(String::new(), t!("dashboard-all-domains"))];
    all.extend(domains.into_iter().map(|d| (d.clone(), d)));
    frame::choice(ui, "domain", 150., domain, &all);
}

pub fn show(ui: &mut egui::Ui, servers: &mut [Managed], alarms: &Book, g: &mut super::Global, view: &mut View) {
    let s = &mut g.dashboard;
    frame::title(ui, &t!("page-names-dashboard"), |ui| {
        frame::right(ui, |ui| {
            frame::choice(ui, "span", 110., &mut s.span, &[Span::Minutes15, Span::Hour].map(|sp| (sp, sp.text())));
            domain_choice(ui, servers, &mut s.domain);
        });
    });
    let shown: Vec<usize> = (0..servers.len()).filter(|i| s.domain.is_empty() || servers.get(*i).is_some_and(|m| domain_of(m) == s.domain)).collect();
    let mut go = None;
    frame::panels(ui, |ui| {
        open_alarms(ui, alarms, servers, &shown, &mut go);
        let conns: Vec<_> = shown.iter().filter_map(|i| servers.get(*i)).map(|m| &m.conn).collect();
        super::trends::show(ui, &conns, now_unix() - s.span.secs());
        frame::panel(ui, &t!("dashboard-servers"), legend, |ui| table(ui, servers, &shown, alarms, &mut s.sort, &mut go));
    });
    if let Some(v) = go {
        *view = v;
    }
}

/// The page an alarm is about: its service's, or the server's Overview.
pub fn page_of(a: &Alarm) -> Page {
    a.condition.service().and_then(Page::of_service).unwrap_or(Page::Overview)
}

fn open_alarms(ui: &mut egui::Ui, alarms: &Book, servers: &[Managed], shown: &[usize], go: &mut Option<View>) {
    let place = |a: &Alarm| shown.iter().copied().find(|i| servers.get(*i).is_some_and(|m| m.conn.label == a.server));
    let open: Vec<(usize, &Alarm)> = alarms.open().into_iter().filter_map(|a| Some((place(a)?, a))).collect();
    let mut history = false;
    frame::panel(ui, &t!("dashboard-alarms"), |ui| history = ui.link(t!("dashboard-history")).clicked(), |ui| {
        if open.is_empty() {
            frame::padded(ui, |ui| kit::state(ui, Some(style::ok(ui.visuals())), &t!("dashboard-no-alarms")));
            return;
        }
        let columns = [
            Col::new(t!("dashboard-column-severity"), 100.),
            Col::new(t!("dashboard-column-server"), 190.),
            Col::new(t!("dashboard-column-source"), 190.),
            Col::rest(t!("dashboard-column-condition")),
            Col::new(t!("dashboard-column-since"), 80.).right(),
        ];
        let clicked = Grid::new("dashboard-alarms", &columns).fit(6. * super::super::grid::ROW).show(ui, open.len(), |r, c, ui| {
            let Some((i, a)) = open.get(r) else { return };
            match c {
                0 => severity(ui, a),
                1 => drop(ui.label(servers.get(*i).map(Managed::name).unwrap_or_default())),
                2 => drop(ui.label(&a.condition.source)),
                3 => drop(ui.label(widgets::strong(ui, &a.condition.text))),
                _ => drop(ui.label(kit::when(a.since))),
            }
        });
        if let Some((i, a)) = clicked.row.and_then(|r| open.get(r)) {
            *go = Some(View::Server(*i, page_of(a)));
        }
    });
    if history {
        *go = Some(View::Alarms);
    }
}

/// An alarm's severity: a lamp, hollow once it is acknowledged, and its name.
pub fn severity(ui: &mut egui::Ui, a: &Alarm) {
    let c = style::severity(ui.visuals(), a.condition.severity);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(9., 16.), egui::Sense::hover());
    widgets::lamp(ui.painter(), rect.center(), a.acknowledged.is_none().then_some(c), c);
    ui.label(widgets::strong(ui, a.condition.severity.text()).color(c));
}

fn legend(ui: &mut egui::Ui) {
    ui.spacing_mut().item_spacing.x = 5.;
    for h in [Health::Disabled, Health::Stopped, Health::Alarm, Health::Started] {
        widgets::quiet(ui, RichText::new(h.text()).small());
        let (rect, _) = ui.allocate_exact_size(egui::vec2(10., 16.), egui::Sense::hover());
        h.paint(ui, rect.center());
        ui.add_space(8.);
    }
}

/// How many are what a server has: "–" when it cannot say.
fn number(n: Option<usize>) -> String {
    n.map_or_else(|| t!("dashboard-unknown"), |n| kit::count(n as f64))
}

fn table(ui: &mut egui::Ui, servers: &[Managed], shown: &[usize], alarms: &Book, sort: &mut Option<Sort>, go: &mut Option<View>) {
    let open = alarms.open();
    let count = |m: &Managed| open.iter().filter(|a| a.server == m.conn.label).count();
    let mut order = shown.to_vec();
    // In trouble first, then by name.
    order.sort_by_key(|i| servers.get(*i).map(|m| (std::cmp::Reverse(alarms.worst(&m.conn.label)), m.conn.link() == Link::Online, m.name().to_lowercase())));
    let last = COLUMNS.len() + 1;
    if let Some(sort) = sort {
        sort.apply(&mut order, |i, c| {
            let Some(m) = servers.get(*i) else { return kit::SortKey::Number(0.) };
            let snap = m.conn.snapshot();
            match c {
                0 => kit::text_key(&m.place().0),
                1 => kit::text_key(&domain_of(m)),
                c if c <= last => {
                    let service = COLUMNS.get(c - 2).and_then(|a| snap.as_ref()?.service(a));
                    kit::SortKey::Number(service.map_or(9., |s| f64::from(Health::of(s, false) as u8)))
                }
                c if c == last + 1 => kit::SortKey::Number(count(m) as f64),
                c if c == last + 2 => kit::SortKey::Number(snap.and_then(|s| s.workstations().map(|w| w.len())).map_or(-1., |n| n as f64)),
                c if c == last + 3 => kit::SortKey::Number(snap.and_then(|s| s.users()).map_or(-1., |u| u.total() as f64)),
                _ => kit::SortKey::Number(snap.map_or(0., |s| s.info.uptime() as f64)),
            }
        });
    }
    let mut columns = vec![Col::rest(t!("dashboard-column-server")), Col::rest(t!("dashboard-column-domain"))];
    columns.extend(COLUMNS.map(|c| Col::new(c, 44.).middle()));
    columns.push(Col::new(t!("dashboard-alarms"), 60.).right());
    columns.push(Col::new(t!("dashboard-column-machines"), 76.).right());
    columns.push(Col::new(t!("dashboard-column-sessions"), 72.).right());
    columns.push(Col::new(t!("dashboard-column-uptime"), 96.).right());
    // Unsorted, no heading is marked.
    let mut marked = sort.unwrap_or(Sort { column: usize::MAX, descending: false });
    let room = (ui.available_height() - super::super::grid::HEAD).max(12. * super::super::grid::ROW);
    let clicked = Grid::new("dashboard-servers", &columns).sort(&mut marked).fit(room).show(ui, order.len(), |r, c, ui| {
        let Some(m) = order.get(r).and_then(|i| servers.get(*i)) else { return };
        let link = m.conn.link();
        let failed = |ui: &mut egui::Ui, text: String| drop(ui.label(widgets::strong(ui, text).color(style::error(ui.visuals()))).on_hover_text(link.text()));
        let online = link == Link::Online;
        let snap = m.conn.snapshot().filter(|_| online);
        match c {
            0 => {
                kit::lamp(ui, kit::server_lamp(ui.visuals(), &link, alarms.worst(&m.conn.label)));
                ui.label(widgets::strong(ui, m.place().0));
            }
            1 => drop(ui.label(domain_of(m))),
            c if c <= last => {
                let acronym = COLUMNS.get(c - 2).copied().unwrap_or("");
                let Some(snap) = &snap else { return };
                let Some(s) = snap.service(acronym) else { return };
                let alarm = open.iter().find(|a| a.server == m.conn.label && a.condition.service() == Some(acronym));
                let health = Health::of(s, alarm.is_some());
                let (rect, response) = ui.allocate_exact_size(egui::vec2(12., 16.), egui::Sense::hover());
                health.paint(ui, rect.center());
                let why = alarm.map_or_else(|| health.text(), |a| a.condition.text.clone());
                response.on_hover_text(t!("dashboard-service-state", service = &s.name, state = why));
            }
            c if c == last + 1 => {
                let n = count(m);
                if n > 0 {
                    ui.label(widgets::strong(ui, n.to_string()).color(style::error(ui.visuals())));
                }
            }
            c if c == last + 2 => drop(ui.label(number(snap.and_then(|s| s.workstations().map(|w| w.len()))))),
            c if c == last + 3 => drop(ui.label(number(snap.and_then(|s| s.users()).map(|u| u.total())))),
            // Why there is no uptime, when the server does not answer.
            _ => match (snap, &link) {
                (Some(s), _) => drop(ui.label(kit::duration(s.info.uptime()))),
                (None, Link::Online | Link::Connecting) => drop(ui.label(t!("dashboard-unknown"))),
                (None, Link::Unreachable(_)) => failed(ui, t!("dashboard-unreachable")),
                (None, Link::LoggedOff(_)) => drop(widgets::quiet(ui, t!("connection-logged-off"))),
                (None, Link::NotSetUp) => failed(ui, t!("dashboard-not-set-up")),
            },
        }
    });
    if clicked.heading.is_some() {
        *sort = Some(marked);
    }
    if let Some(i) = clicked.row.and_then(|r| order.get(r)) {
        // On a service's mark: that service.
        let page = clicked.column.checked_sub(2).and_then(|c| COLUMNS.get(c)).and_then(|a| Page::of_service(a));
        let shown = page.filter(|p| servers.get(*i).is_some_and(|m| !p.hidden(&m.conn)));
        *go = Some(View::Server(*i, shown.unwrap_or(Page::Overview)));
    }
}
