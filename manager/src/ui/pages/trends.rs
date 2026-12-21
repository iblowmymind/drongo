//! The trend graphs of the Dashboard and of a server's Overview: what
//! comes in and goes out of the servers, added up over all given.

use super::super::kit;
use super::super::{style, widgets};
use crate::fleet::Connection;
use eframe::egui;

/// Two counters and their names in the legend, shown as rates.
struct Chart {
    title: String,
    series: [(String, &'static str); 2],
    text: fn(f64) -> String,
}

fn per_second(v: f64) -> String {
    t!("trends-bytes-per-second", amount = kit::bytes(v))
}

fn charts() -> [Chart; 3] {
    let (received, sent) = (t!("trends-received"), t!("trends-sent"));
    [
        Chart { title: t!("trends-network"), series: [(received.clone(), "ethernet.bytesReceived"), (sent.clone(), "ethernet.bytesSent")], text: per_second },
        Chart { title: t!("trends-serial"), series: [(received, "ecs.received"), (sent, "ecs.sent")], text: per_second },
        Chart { title: t!("trends-files"), series: [(t!("trends-retrieved"), "file.retrieves"), (t!("trends-stored"), "file.stores")], text: |v| t!("trends-files-per-second", rate = format!("{v:.1}")) },
    ]
}

/// The graphs side by side, from `since` (Unix seconds) to now.
pub fn show(ui: &mut egui::Ui, servers: &[&Connection], since: i64) {
    let charts = charts();
    let gap = std::mem::replace(&mut ui.spacing_mut().item_spacing.x, style::PAD);
    ui.columns(charts.len(), |cols| {
        for (ui, chart) in cols.iter_mut().zip(&charts) {
            ui.spacing_mut().item_spacing.x = gap;
            widgets::card(ui, "", |ui| {
                let legend = chart.series.each_ref().map(|(name, _)| name.clone());
                let [a, b] = legend;
                let legend = [(Some(style::series(ui.visuals(), 0)), a), (Some(style::series(ui.visuals(), 1)), b)];
                kit::card_title(ui, &chart.title, |ui| kit::legend(ui, &legend));
                let series = chart.series.each_ref().map(|(name, counter)| {
                    let each: Vec<_> = servers.iter().map(|c| c.history(|h| h.rate(counter, since))).collect();
                    (name.as_str(), crate::history::total(&each))
                });
                kit::graph(ui, 72., &series, &chart.text);
            });
        }
    });
    ui.spacing_mut().item_spacing.x = gap;
}
