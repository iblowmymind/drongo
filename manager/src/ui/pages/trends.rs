//! The trend graphs of the Dashboard and of a server's Overview: what
//! comes in and goes out of the servers, added up over all given.

use super::super::{frame, kit};
use crate::fleet::Connection;
use eframe::egui;

/// Two counters and their names in the legend, shown as rates.
struct Chart {
    title: String,
    /// The seconds a rate is over.
    per: f64,
    series: [(String, &'static str); 2],
    text: fn(f64) -> String,
}

fn per_second(v: f64) -> String {
    t!("dashboard-graph-bytes-per-second", amount = kit::bytes(v))
}

fn charts() -> [Chart; 3] {
    let (received, sent) = (t!("dashboard-graph-received"), t!("dashboard-graph-sent"));
    [
        Chart { title: t!("dashboard-graph-network"), per: 1., series: [(sent.clone(), "ethernet.bytesSent"), (received.clone(), "ethernet.bytesReceived")], text: per_second },
        Chart { title: t!("dashboard-graph-serial"), per: 1., series: [(sent, "ecs.sent"), (received, "ecs.received")], text: per_second },
        Chart {
            title: t!("dashboard-graph-files"),
            per: 60.,
            series: [(t!("dashboard-graph-retrieved"), "file.retrieves"), (t!("dashboard-graph-stored"), "file.stores")],
            text: |v| t!("dashboard-graph-files-per-minute", rate = if v < 10. && v.fract() > 0.05 { format!("{v:.1}") } else { kit::count(v) }),
        },
    ]
}

/// The graphs side by side, from `since` (Unix seconds) to now.
pub fn show(ui: &mut egui::Ui, servers: &[&Connection], since: i64) {
    let charts = charts();
    frame::row_of(ui, charts.len(), |ui, n| {
        if let Some(chart) = charts.get(n) {
            draw(ui, chart, servers, since);
        }
    });
}

/// What goes over one server's serial lines.
pub fn serial(ui: &mut egui::Ui, server: &Connection, since: i64) {
    let [_, chart, _] = charts();
    draw(ui, &chart, &[server], since);
}

/// The packets one server routes over its circuits.
pub fn routed(ui: &mut egui::Ui, server: &Connection, since: i64) {
    let chart = Chart {
        title: t!("dashboard-graph-routed"),
        per: 1.,
        series: [(t!("dashboard-graph-sent"), "irs.sent"), (t!("dashboard-graph-received"), "irs.received")],
        text: |v| t!("dashboard-graph-packets-per-second", rate = if v < 10. && v.fract() > 0.05 { format!("{v:.1}") } else { kit::count(v) }),
    };
    draw(ui, &chart, &[server], since);
}

fn draw(ui: &mut egui::Ui, chart: &Chart, servers: &[&Connection], since: i64) {
    frame::panel(ui, &chart.title, |_| {}, |ui| {
        egui::Frame::new().inner_margin(egui::Margin::symmetric(8, 5)).show(ui, |ui| {
            let series = chart.series.each_ref().map(|(name, counter)| {
                let each: Vec<_> = servers.iter().map(|c| c.history(|h| h.rate(counter, since))).collect();
                let points = crate::history::total(&each).into_iter().map(|(t, v)| (t, v * chart.per)).collect();
                (name.as_str(), points)
            });
            kit::graph_legend(ui, &series, &chart.text);
            kit::graph(ui, 128., &series, &chart.text);
        });
    });
}
