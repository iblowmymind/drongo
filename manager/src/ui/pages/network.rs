//! How the server is on the network and who is on it: the workstations on
//! an Ethernet it hosts, with what the chosen one is and has asked to
//! boot, its client sessions and the Executives open on it.

use super::super::grid::{Col, Grid};
use super::super::kit::{self, Fetch, Here, Sort, SortKey};
use super::super::{frame, style, widgets};
use super::{boot, Page};
use crate::fleet::Allowed;
use crate::model::{BootRequest, BootResult, Session, Station};
use eframe::egui::{self, RichText};
use serde_json::json;
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Workstations,
    Sessions,
    Executives,
}

#[derive(Default)]
pub struct State {
    sessions: Fetch<Vec<Session>>,
    tab: Tab,
    filter: String,
    sort: Sort,
    /// The workstation chosen, by its id.
    station: Option<u64>,
}

/// What a tab lists.
struct Table {
    columns: Vec<Col>,
    rows: Vec<Row>,
}

struct Row {
    /// The workstation it is of.
    station: Option<u64>,
    cells: Vec<Cell>,
}

impl From<Vec<Cell>> for Row {
    fn from(cells: Vec<Cell>) -> Row {
        Row { station: None, cells }
    }
}

/// A cell: its text, how it is shown and what it sorts by.
struct Cell {
    text: String,
    look: Look,
    sort: SortKey,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    Plain,
    Strong,
    Bad,
    Warn,
}

impl Cell {
    fn text(text: impl Into<String>) -> Cell {
        let text = text.into();
        Cell { sort: kit::text_key(&text), text, look: Look::Plain }
    }
    fn when(time: Option<i64>) -> Cell {
        Cell { text: time.map(kit::moment).unwrap_or_default(), look: Look::Plain, sort: SortKey::Number(time.unwrap_or(0) as f64) }
    }
    fn look(mut self, look: Look) -> Cell {
        self.look = look;
        self
    }
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let s = here.snap.clone();
    if here.allowed("server.sessions") == Allowed::Yes {
        st.sessions.keep_fresh(here.conn, "server.sessions", json!({}), Duration::from_secs(5));
    }
    frame::title(ui, &t!("network-title"), |_| {});
    let mut facts = vec![(t!("network-xns"), kit::xerox_number(s.info.network_number))];
    facts.extend(s.info.pup_network.map(|n| (t!("network-pup"), format!("{n:o}#"))));
    facts.push((t!("network-attachment"), s.info.network.clone()));
    frame::facts(ui, &facts, |_| {});
    let tab = |is: Tab, name: String, n: Option<usize>| match n {
        Some(n) => frame::Tab::new(is, name).count(n),
        None => frame::Tab::new(is, name),
    };
    let tabs = [
        tab(Tab::Workstations, t!("network-workstations"), s.workstations().map(|w| w.len())),
        tab(Tab::Sessions, t!("network-sessions"), st.sessions.ok().map(Vec::len)),
        tab(Tab::Executives, t!("network-executives"), s.executives.as_ref().map(Vec::len)),
    ];
    if frame::tabs_over(ui, &tabs, &mut st.tab, |_| {}) {
        st.sort = Sort::default();
    }
    let mut copy = false;
    frame::bar(ui, |ui| {
        kit::filter(ui, &mut st.filter, &t!("network-filter"), 240.);
        frame::right(ui, |ui| copy = ui.button(t!("network-copy-csv")).clicked());
    });
    let (id, table) = match st.tab {
        Tab::Workstations => match workstations(here) {
            Some(t) => ("stations", t),
            None => return frame::padded(ui, |ui| drop(ui.label(t!("network-stations-elsewhere")))),
        },
        Tab::Sessions => match here.allowed("server.sessions") {
            Allowed::Yes => match st.sessions.show(ui) {
                Some(list) => ("sessions", sessions(list)),
                None => return,
            },
            other @ (Allowed::Scope(_) | Allowed::Missing | Allowed::Unknown) => return frame::padded(ui, |ui| kit::unavailable(ui, kit::Subject::Sessions, other)),
        },
        Tab::Executives => match executives(here) {
            Some(t) => ("executives", t),
            None => return frame::padded(ui, |ui| kit::unavailable(ui, kit::Subject::Executives, here.allowed("server.executives"))),
        },
    };
    let Table { columns, mut rows } = table;
    rows.retain(|r| kit::matches(&st.filter, &r.cells.iter().map(|c| c.text.as_str()).collect::<Vec<_>>().join(" ")));
    st.sort.apply(&mut rows, |r, c| r.cells.get(c).map_or(SortKey::Number(0.), |c| c.sort.clone()));
    if copy {
        let headers: Vec<&str> = columns.iter().map(|c| c.title.as_str()).collect();
        let lines: Vec<Vec<String>> = rows.iter().map(|r| r.cells.iter().map(|c| c.text.clone()).collect()).collect();
        ui.ctx().copy_text(kit::csv(&headers, &lines));
    }
    let chosen = s.workstations().into_iter().flatten().find(|w| st.tab == Tab::Workstations && st.station == Some(w.id));
    if let Some(w) = chosen {
        frame::pane(ui, frame::At::Bottom, "network-station", 270., |ui| station_pane(ui, here, w));
    }
    let selected = chosen.and_then(|w| rows.iter().position(|r| r.station == Some(w.id)));
    let clicked = Grid::new(id, &columns).sort(&mut st.sort).selected(selected).show(ui, rows.len(), |r, c, ui| {
        let Some(cell) = rows.get(r).and_then(|r| r.cells.get(c)) else { return };
        let text = match cell.look {
            Look::Plain => RichText::new(&cell.text),
            Look::Strong => widgets::strong(ui, &cell.text),
            Look::Bad => widgets::strong(ui, &cell.text).color(style::error(ui.visuals())),
            Look::Warn => widgets::strong(ui, &cell.text).color(style::warn(ui.visuals())),
        };
        ui.label(text).on_hover_text(&cell.text);
    });
    if let Some(id) = clicked.row.and_then(|r| rows.get(r)).and_then(|r| r.station) {
        st.station = Some(id);
    }
}

/// What the chosen workstation is, beside the boot files it asked for.
fn station_pane(ui: &mut egui::Ui, here: &mut Here, w: &Station) {
    frame::band(ui, &w.who(), |ui| {
        frame::right(ui, |ui| {
            // One not registered yet, while the Clearinghouse is there to take it.
            let new = w.processor.clone().filter(|_| w.name.is_none() && !Page::Clearinghouse.hidden(here.conn));
            if here.button_when(ui, new.is_some(), "chs.workstation.add", &t!("network-register-button")) {
                here.go = new.map(kit::Go::AddWorkstation);
            }
        });
    });
    let half = ui.available_width() * 0.4;
    frame::pane(ui, frame::At::Left, "network-station-facts", half, |ui| {
        egui::ScrollArea::vertical().id_salt("station").auto_shrink([false, false]).show(ui, |ui| {
            frame::padded(ui, |ui| {
                widgets::form(ui, "network-station-form", |ui| {
                    let facts = [
                        (t!("network-name-label"), &w.name),
                        (t!("network-protocol-header"), &w.protocol),
                        (t!("network-processor-header"), &w.processor),
                        (t!("network-pup-address-label"), &w.address),
                        (t!("network-connected-from-header"), &Some(w.peer.clone())),
                    ];
                    for (label, value) in facts {
                        if let Some(value) = value {
                            widgets::row(ui, &label, |ui| ui.add(egui::Label::new(value).selectable(true)));
                        }
                    }
                });
            });
        });
    });
    let Some(requests) = &here.snap.boot_requests else {
        return frame::padded(ui, |ui| kit::unavailable(ui, kit::Subject::BootRequests, here.allowed("boot.requests")));
    };
    let mut rows: Vec<&BootRequest> = requests.iter().filter(|r| w.asked(r)).collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.last));
    let columns = [Col::new(t!("boot-col-request"), 150.), Col::new(t!("boot-col-number"), 190.), Col::rest(t!("boot-col-file")), Col::new(t!("boot-col-result"), 120.)];
    Grid::new("network-station-requests", &columns).show(ui, rows.len(), |r, c, ui| {
        let Some(r) = rows.get(r) else { return };
        match c {
            0 => drop(ui.label(kit::stamp(r.last))),
            1 => drop(ui.label(boot::request_number(r))),
            2 => drop(ui.label(r.file.as_deref().unwrap_or_default())),
            _ => boot::result_cell(ui, r),
        }
    });
}

/// The workstations on the Ethernet the server hosts, and what each last
/// asked to boot; None when it hosts none.
fn workstations(here: &Here) -> Option<Table> {
    let list = here.snap.workstations()?;
    let columns = vec![
        Col::new(t!("network-station-header"), 220.),
        Col::new(t!("network-protocol-header"), 80.),
        Col::new(t!("network-processor-header"), 150.),
        Col::new(t!("network-connected-from-header"), 160.),
        Col::rest(t!("network-boot-header")),
        Col::new(t!("network-result-header"), 130.),
        Col::new(t!("network-time-header"), 120.).right(),
    ];
    let rows = list
        .iter()
        .map(|w| {
            let boot = w.boot.as_ref();
            let asked = boot.map(|b| {
                let number = kit::boot_number_short(b.xns, b.number);
                b.file.as_ref().map_or(number.clone(), |f| t!("network-boot-file", number = number, file = f.rsplit('>').next().unwrap_or(f)))
            });
            let result = boot.map_or_else(|| Cell::text(""), |b| Cell::text(b.result.text()).look(if b.result == BootResult::Sent { Look::Plain } else { Look::Bad }));
            let cells = vec![
                Cell::text(w.who()).look(if w.name.is_some() || w.address.is_some() { Look::Strong } else { Look::Plain }),
                Cell::text(w.protocol.clone().unwrap_or_default()),
                Cell::text(w.processor.clone().unwrap_or_default()),
                Cell::text(w.peer.clone()),
                Cell::text(asked.unwrap_or_default()),
                result,
                Cell::when(boot.map(|b| b.last)),
            ];
            Row { station: Some(w.id), cells }
        })
        .collect();
    Some(Table { columns, rows })
}

fn sessions(list: &[Session]) -> Table {
    let columns = vec![
        Col::rest(t!("network-user-header")),
        Col::new(t!("network-service-header"), 160.),
        Col::new(t!("network-protocol-header"), 130.),
        Col::new(t!("network-peer-header"), 220.),
        Col::new(t!("network-since-header"), 120.).right(),
        Col::new(t!("network-last-activity-header"), 120.).right(),
    ];
    let rows = list
        .iter()
        .map(|x| {
            vec![
                Cell::text(x.user.clone().unwrap_or_default()).look(Look::Strong),
                Cell::text(x.service.clone()),
                Cell::text(x.protocol.clone()),
                Cell::text(x.peer.clone().unwrap_or_default()),
                Cell::when(Some(x.since)),
                Cell::when(x.last_activity),
            ]
            .into()
        })
        .collect();
    Table { columns, rows }
}

fn executives(here: &Here) -> Option<Table> {
    let list = here.snap.executives.as_ref()?;
    let columns = vec![
        Col::rest(t!("network-user-header")),
        Col::new(t!("network-enabled-header"), 100.),
        Col::new(t!("network-connected-from-header"), 220.),
        Col::new(t!("network-opened-header"), 120.).right(),
        Col::new(t!("network-last-activity-header"), 120.).right(),
    ];
    let rows = list
        .iter()
        .map(|e| {
            let enabled = if e.enabled { Cell::text(t!("network-enabled-yes")).look(Look::Warn) } else { Cell::text(t!("network-enabled-no")) };
            vec![Cell::text(e.user.clone().unwrap_or_default()).look(Look::Strong), enabled, Cell::text(e.host.clone()), Cell::when(Some(e.created)), Cell::when(Some(e.last_activity))].into()
        })
        .collect();
    Some(Table { columns, rows })
}
