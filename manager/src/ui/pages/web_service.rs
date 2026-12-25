//! The Web Service page: where the web client is reached, how it looks to
//! everyone, and the screen fonts its documents are drawn with.

mod appearance;
mod fonts;
mod preview;

use super::super::kit::{self, Fetch, Here};
use super::super::{addresses::Addresses, frame, theme::Theme};
use crate::fleet::Allowed;
use eframe::egui;
use serde::Deserialize;
use serde_json::{json, Value};
use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

/// `webClient.status`.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
struct Status {
    name: String,
    theme: Value,
    logo: Option<String>,
    background: Option<String>,
}

impl Status {
    fn theme(&self) -> Theme {
        Theme::parse(&self.theme).unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Addresses,
    Appearance,
    Fonts,
}

#[derive(Default)]
pub struct State {
    tab: Tab,
    status: Fetch<Status>,
    /// A change was sent, whose result is read when it is answered.
    changed: bool,
    addresses: Addresses,
    appearance: appearance::Appearance,
    fonts: fonts::Fonts,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    if std::mem::replace(&mut st.changed, !here.settled()) && here.settled() {
        st.status.expire();
        st.fonts.expire();
        st.addresses.expire();
    }
    let allowed = here.allowed("webClient.status");
    if allowed == Allowed::Yes {
        st.status.keep_fresh(here.conn, "webClient.status", json!({}), Duration::from_secs(10));
    }
    let status = st.status.ok().cloned();
    st.addresses.follow(here, "WS");
    let reached: Vec<String> = st.addresses.reached().map(str::to_string).collect();
    super::services::title(ui, here, "WS", &t!("pages-web-service"), |ui, here| open(ui, here, &reached));
    match allowed {
        Allowed::Yes => {}
        Allowed::Scope(_) | Allowed::Missing | Allowed::Unknown => return frame::padded(ui, |ui| kit::unavailable(ui, kit::Subject::WebClient, allowed)),
    }
    let Some(status) = status else {
        return frame::padded(ui, |ui| {
            st.status.show(ui);
        });
    };
    st.appearance.follow(ui.ctx(), here, &status);
    let tabs = [frame::Tab::new(Tab::Addresses, t!("web-service-tab-addresses")), frame::Tab::new(Tab::Appearance, t!("web-service-tab-appearance")), frame::Tab::new(Tab::Fonts, t!("web-service-tab-fonts"))];
    let mut tab = st.tab;
    frame::tabs_over(ui, &tabs, &mut tab, |ui| {
        frame::right(ui, |ui| match st.tab {
            Tab::Addresses => {
                if let Some(all) = st.addresses.buttons(ui, here) {
                    here.change(t!("web-service-moved"), "services.addresses.set", json!({"service": "WS", "addresses": all}));
                }
            }
            Tab::Appearance => st.appearance.buttons(ui, here),
            Tab::Fonts => st.fonts.buttons(ui, here),
        });
    });
    st.tab = tab;
    match tab {
        Tab::Addresses => st.addresses.show(ui, here),
        Tab::Appearance => st.appearance.show(ui, here, &status),
        Tab::Fonts => st.fonts.show(ui, here),
    }
}

fn open(ui: &mut egui::Ui, here: &Here, at: &[String]) {
    let url = at.iter().find_map(|at| reached(at, &here.conn.endpoint.address));
    let r = ui.add_enabled(url.is_some(), egui::Button::new(t!("web-service-open")));
    let r = if at.is_empty() { r } else { r.on_disabled_hover_text(t!("web-service-only-there")) };
    if let Some(url) = url.filter(|_| r.clicked()) {
        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
    }
}

/// The page of a client listening at `at`, for whoever reaches the same
/// server's management at `server`; None if it answers only over there.
fn reached(at: &str, server: &str) -> Option<String> {
    let at: SocketAddr = at.parse().ok()?;
    let host = server.rsplit_once(':').map_or(server, |(h, _)| h);
    let here = host == "localhost" || host.trim_matches(['[', ']']).parse::<IpAddr>().is_ok_and(|a| a.is_loopback());
    if at.ip().is_unspecified() || (at.ip().is_loopback() && here) {
        return Some(format!("http://{host}:{}", at.port()));
    }
    (!at.ip().is_loopback()).then(|| format!("http://{at}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_opens_where_the_person_can_reach_it() {
        assert_eq!(reached("0.0.0.0:3338", "kestrel.example:3335").as_deref(), Some("http://kestrel.example:3338"));
        assert_eq!(reached("127.0.0.1:3338", "localhost:3335").as_deref(), Some("http://localhost:3338"));
        assert_eq!(reached("[::1]:3338", "[::1]:3335").as_deref(), Some("http://[::1]:3338"));
        assert_eq!(reached("10.0.0.4:80", "10.0.0.9:3335").as_deref(), Some("http://10.0.0.4:80"));
        assert_eq!(reached("127.0.0.1:3338", "10.0.0.9:3335"), None);
    }
}
