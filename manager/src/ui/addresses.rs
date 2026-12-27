//! Where a service people reach over HTTP or Telnet answers: a line for each of its
//! addresses, with the port, and why one is not reached.

use super::icons::Icon;
use super::kit::{self, Draft, Fetch, Here};
use super::{frame, style, widgets};
use eframe::egui;
use serde::Deserialize;
use serde_json::json;
use std::time::Duration;

/// The most addresses the server keeps.
const MAX: usize = 16;

/// A profile entry of `services.addresses`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
struct Entry {
    entry: String,
    addresses: Vec<Address>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct Address {
    address: String,
    at: Option<String>,
    error: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Reach {
    #[default]
    ThisComputer,
    Everywhere,
    /// One of the computer's own names or addresses, which is typed.
    One,
}

/// An address as edited.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Line {
    reach: Reach,
    host: String,
    port: String,
}

impl Line {
    fn read(address: &str) -> Line {
        let (host, port) = address.rsplit_once(':').unwrap_or((address, ""));
        let (reach, host) = match host {
            "localhost" => (Reach::ThisComputer, ""),
            "0.0.0.0" => (Reach::Everywhere, ""),
            h => (Reach::One, h),
        };
        Line { reach, host: host.to_string(), port: port.to_string() }
    }

    /// As the server keeps it; None until it is all there.
    fn written(&self) -> Option<String> {
        let port = self.port.trim().parse::<u16>().ok()?;
        let host = match self.reach {
            Reach::ThisComputer => "localhost",
            Reach::Everywhere => "0.0.0.0",
            Reach::One => self.host.trim(),
        };
        (!host.is_empty() && !host.contains(',')).then(|| format!("{host}:{port}"))
    }

    fn beyond_this_computer(&self) -> bool {
        match self.reach {
            Reach::ThisComputer => false,
            Reach::Everywhere => true,
            Reach::One => {
                let host = self.host.trim().trim_matches(['[', ']']);
                !host.is_empty() && !host.parse::<std::net::IpAddr>().is_ok_and(|a| a.is_loopback())
            }
        }
    }
}

#[derive(Default)]
pub struct Addresses {
    fetch: Fetch<Vec<Entry>>,
    draft: Draft<Vec<Line>>,
}

impl Addresses {
    /// Keep up with what the server says of `service`, by its acronym.
    pub fn follow(&mut self, here: &mut Here, service: &str) {
        if here.may("services.addresses") {
            self.fetch.keep_fresh(here.conn, "services.addresses", json!({"service": service}), Duration::from_secs(10));
        }
        if self.fetch.ok().is_some() {
            let now = self.all().iter().map(|a| Line::read(&a.address)).collect();
            self.draft.follow(service, now);
        }
    }

    pub fn expire(&mut self) {
        self.fetch.expire();
    }

    fn all(&self) -> &[Address] {
        self.fetch.ok().and_then(|e| e.first()).map_or(&[], |e| &e.addresses)
    }

    /// Where it is reached now.
    pub fn reached(&self) -> impl Iterator<Item = &str> {
        self.all().iter().filter_map(|a| a.at.as_deref())
    }

    /// What Save sends; None while something is left to fill in.
    fn written(&self) -> Option<Vec<String>> {
        self.draft.now.iter().map(Line::written).collect::<Option<Vec<_>>>().filter(|v| !v.is_empty())
    }

    /// Revert and Save, for the right of a band; what to move the service
    /// to, once Save is pressed.
    pub fn buttons(&mut self, ui: &mut egui::Ui, here: &Here) -> Option<Vec<String>> {
        let written = self.written();
        let can = written.is_some() && here.may("services.addresses.set") && here.settled();
        self.draft.buttons(ui, can).then_some(written).flatten()
    }

    pub fn show(&mut self, ui: &mut egui::Ui, here: &Here) {
        if self.fetch.ok().is_none() {
            return frame::padded(ui, |ui| {
                self.fetch.show(ui);
            });
        }
        let known = self.all().to_vec();
        let may = here.may("services.addresses.set");
        frame::padded(ui, |ui| {
            ui.add_enabled_ui(may, |ui| {
                ui.spacing_mut().item_spacing.y = 8.;
                let one = self.draft.now.len() < 2;
                let mut gone = None;
                for (n, line) in self.draft.now.iter_mut().enumerate() {
                    if row(ui, n, line, one, &known) {
                        gone = Some(n);
                    }
                }
                if let Some(n) = gone {
                    self.draft.now.remove(n);
                }
                if ui.add_enabled(self.draft.now.len() < MAX, egui::Button::new(t!("service-addresses-add"))).clicked() {
                    let port = self.draft.now.last().map(|l| l.port.clone()).unwrap_or_default();
                    self.draft.now.push(Line { reach: Reach::One, host: String::new(), port });
                }
                if self.draft.now.iter().any(Line::beyond_this_computer) {
                    ui.add_space(4.);
                    widgets::warning(ui, &t!("service-addresses-plain"));
                }
            });
        });
    }
}

/// One address; true to remove it.
fn row(ui: &mut egui::Ui, n: usize, line: &mut Line, only: bool, known: &[Address]) -> bool {
    let choices = [(Reach::ThisComputer, t!("service-addresses-this-computer")), (Reach::Everywhere, t!("service-addresses-everywhere")), (Reach::One, t!("service-addresses-one"))];
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 8.;
        frame::choice(ui, &format!("address-{n}"), 190., &mut line.reach, &choices);
        if line.reach == Reach::One {
            let r = ui.add(widgets::text_edit(&mut line.host).hint_text(t!("service-addresses-host-hint")).desired_width(170.));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, t!("service-addresses-host")));
        }
        widgets::quiet(ui, t!("service-addresses-port"));
        let wrong = line.port.trim().parse::<u16>().is_err();
        let mut port = widgets::text_edit(&mut line.port).desired_width(52.).char_limit(5);
        if wrong {
            port = port.text_color(style::error(ui.visuals()));
        }
        ui.add(port);
        let gone = !only && widgets::icon_button(ui, Icon::Cross, false, &t!("service-addresses-remove")).clicked();
        let is = line.written().and_then(|w| known.iter().find(|a| a.address == w));
        if let Some(why) = is.and_then(|a| a.error.as_deref()) {
            ui.label(egui::RichText::new(t!("service-addresses-not-reached", why = why)).color(style::error(ui.visuals())));
        } else if is.is_some_and(|a| a.at.is_some()) {
            kit::lamp(ui, Some(style::ok(ui.visuals()))).on_hover_text(t!("service-addresses-reached"));
        }
        gone
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_reads_back_as_the_server_keeps_it() {
        for a in ["localhost:3337", "0.0.0.0:80", "10.0.0.4:3337", "[::1]:3337", "kestrel.example:3337"] {
            assert_eq!(Line::read(a).written().as_deref(), Some(a));
        }
        assert_eq!(Line { reach: Reach::One, host: " ".into(), port: "80".into() }.written(), None);
        assert_eq!(Line { reach: Reach::ThisComputer, host: String::new(), port: "70000".into() }.written(), None);
        assert_eq!(Line { reach: Reach::One, host: "a:1,b".into(), port: "80".into() }.written(), None);
    }

    #[test]
    fn only_an_address_others_can_reach_is_warned_about() {
        let beyond = |a: &str| Line::read(a).beyond_this_computer();
        assert!(!beyond("localhost:1") && !beyond("127.0.0.1:1") && !beyond("[::1]:1"));
        assert!(beyond("0.0.0.0:1") && beyond("10.0.0.4:1") && beyond("kestrel.example:1"));
    }
}
