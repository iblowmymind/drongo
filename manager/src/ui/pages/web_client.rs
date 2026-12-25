//! The Web Client page: whether and where the web client is served, how it
//! looks to everyone, and the screen fonts its documents are drawn with.

mod appearance;
mod fonts;
mod preview;

use super::super::kit::{self, Fetch, Here};
use super::super::{frame, theme::Theme};
use crate::fleet::Allowed;
use eframe::egui;
use serde::Deserialize;
use serde_json::{json, Value};
use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

/// `webClient.status`.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
struct Status {
    on: bool,
    address: String,
    listening: Option<String>,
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
    Appearance,
    Fonts,
}

#[derive(Default)]
pub struct State {
    tab: Tab,
    status: Fetch<Status>,
    /// A change was sent, whose result is read when it is answered.
    changed: bool,
    appearance: appearance::Appearance,
    fonts: fonts::Fonts,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    if std::mem::replace(&mut st.changed, !here.settled()) && here.settled() {
        st.status.expire();
        st.fonts.expire();
    }
    let allowed = here.allowed("webClient.status");
    if allowed == Allowed::Yes {
        st.status.keep_fresh(here.conn, "webClient.status", json!({}), Duration::from_secs(10));
    }
    let status = st.status.ok().cloned();
    let title = t!("pages-web-client");
    let here = std::cell::RefCell::new(here);
    frame::title_after(
        ui,
        |ui| {
            if let Some(s) = &status {
                switch(ui, &mut here.borrow_mut(), s);
            }
        },
        &title,
        |ui| {
            frame::right(ui, |ui| {
                if let Some(s) = &status {
                    open(ui, &here.borrow(), s);
                }
            });
        },
    );
    let here = here.into_inner();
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
    let tabs = [frame::Tab::new(Tab::Appearance, t!("web-client-tab-appearance")), frame::Tab::new(Tab::Fonts, t!("web-client-tab-fonts"))];
    let mut tab = st.tab;
    frame::tabs_over(ui, &tabs, &mut tab, |ui| {
        frame::right(ui, |ui| match st.tab {
            Tab::Appearance => st.appearance.buttons(ui, here),
            Tab::Fonts => st.fonts.buttons(ui, here),
        });
    });
    st.tab = tab;
    match tab {
        Tab::Appearance => st.appearance.show(ui, here, &status),
        Tab::Fonts => st.fonts.show(ui, here),
    }
}

fn switch(ui: &mut egui::Ui, here: &mut Here, s: &Status) {
    // One that is on and not reached is turned on again, which says why.
    let on = s.on && s.listening.is_some();
    let r = kit::switch(ui, on, here.may("webClient.serve") && here.settled());
    let r = match kit::why_not(here.allowed("webClient.serve")) {
        Some(why) => r.on_hover_text(why),
        None => r.on_hover_text(if on { t!("web-client-turn-off") } else { t!("web-client-turn-on") }),
    };
    if r.clicked() {
        here.change(if on { t!("web-client-turned-off") } else { t!("web-client-turned-on") }, "webClient.serve", json!({"on": !on}));
    }
}

fn open(ui: &mut egui::Ui, here: &Here, s: &Status) {
    let url = s.listening.as_deref().and_then(|at| reached(at, &here.conn.endpoint.address));
    let r = ui.add_enabled(url.is_some(), egui::Button::new(t!("web-client-open")));
    let r = if s.listening.is_some() { r.on_disabled_hover_text(t!("web-client-only-there")) } else { r };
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
