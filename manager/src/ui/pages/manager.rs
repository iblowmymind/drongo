//! The Manager Service page: where the Drongo Manager, as a program and in
//! a browser, reaches this server.

use super::super::kit::Here;
use super::super::{addresses::Addresses, frame};
use eframe::egui;
use serde_json::json;

/// The service, by the server's acronym.
pub const SERVICE: &str = "MGR";

#[derive(Default)]
pub struct State {
    /// A change was sent, whose result is read when it is answered.
    changed: bool,
    addresses: Addresses,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    if std::mem::replace(&mut st.changed, !here.settled()) && here.settled() {
        st.addresses.expire();
    }
    st.addresses.follow(here, SERVICE);
    super::services::title(ui, here, SERVICE, &t!("page-names-manager"), |_, _| {});
    frame::band(ui, &t!("manager-service-addresses"), |ui| {
        frame::right(ui, |ui| {
            if let Some(all) = st.addresses.buttons(ui, here) {
                save(here, &all);
            }
        });
    });
    st.addresses.show(ui, here);
}

/// Move the service, after asking if that disconnects this Manager.
fn save(here: &mut Here, all: &[String]) {
    let params = json!({"service": SERVICE, "addresses": all});
    let (done, method) = (t!("manager-service-moved"), "services.addresses.set");
    let by = here.conn.endpoint.address.clone();
    if still_reached(&by, all) {
        here.change(done, method, params);
    } else {
        here.confirm(&t!("manager-service-move-title"), t!("manager-service-move-text", address = by), &t!("manager-service-move"), true, done, vec![(method, params)]);
    }
}

/// Whether a server reached at `by` still is once it answers at `all`.
fn still_reached(by: &str, all: &[String]) -> bool {
    let parts = |a: &str| a.rsplit_once(':').map(|(host, port)| (host.replace("127.0.0.1", "localhost").to_ascii_lowercase(), port.to_string()));
    let Some((host, port)) = parts(by) else { return false };
    all.iter().filter_map(|a| parts(a)).any(|(h, p)| p == port && (h == host || h == "0.0.0.0"))
}

#[cfg(test)]
mod tests {
    use super::still_reached;

    #[test]
    fn a_move_that_keeps_the_address_in_use_asks_nothing() {
        let kept = |by: &str, all: &[&str]| still_reached(by, &all.iter().map(|a| (*a).to_string()).collect::<Vec<_>>());
        assert!(kept("localhost:3335", &["localhost:4000", "127.0.0.1:3335"]));
        assert!(kept("10.0.0.4:3337", &["0.0.0.0:3337"]));
        assert!(!kept("localhost:3337", &["localhost:3335"]));
        assert!(!kept("10.0.0.4:3337", &["localhost:3337"]));
    }
}
