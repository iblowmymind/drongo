//! Genesis: the first setup of a server whose prefix is empty, as the
//! SDS genesis utility does it.  Until it is done the server answers
//! nothing but `genesis.*`, so this page stands in for all the others.
//!
//! The page checks that nothing is left empty, that the network number is
//! one and that the two passwords agree; the server reads the fields, and marks the field the server names when it refuses one.

use crate::client::Error;
use crate::fleet::Connection;
use crate::model::{self, Genesis};
use crate::ui::{adapters, frame, network_number, style, widgets};
use eframe::egui;
use serde_json::json;

/// Whether the server begins its network or comes to one that has servers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    First,
    Join,
}

/// How the server is on its Ethernet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Attachment {
    /// Its own NetHub if it is the first, the network's if it joins.
    #[default]
    NetHub,
    /// An adapter of its computer.
    Ethernet,
}

/// One field of the form, by the name the server gives it in a fault's
/// `data.field`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Hub,
    Adapter,
    Network,
    Server,
    Domain,
    Organization,
    Admin,
    Password,
    FileService,
    Description,
}

impl Field {
    pub fn from_server(name: &str) -> Option<Field> {
        Some(match name {
            "hub" => Field::Hub,
            "adapter" => Field::Adapter,
            "network" => Field::Network,
            "server" => Field::Server,
            "domain" => Field::Domain,
            "organization" => Field::Organization,
            "admin" | "admin.name" => Field::Admin,
            "password" | "admin.password" => Field::Password,
            "fileService" => Field::FileService,
            "description" => Field::Description,
            _ => return None,
        })
    }
}

/// Where the setup is.
#[derive(Debug, Default)]
enum Run {
    #[default]
    Editing,
    Running(u64),
    Refused { field: Option<Field>, why: String },
}

#[derive(Default)]
pub struct State {
    pub place: Option<Place>,
    pub attachment: Attachment,
    pub adapter: String,
    adapters: adapters::State,
    pub hub: String,
    pub network: String,
    pub server: String,
    pub description: String,
    pub domain: String,
    pub organization: String,
    pub admin: String,
    pub password: String,
    pub again: String,
    pub file_service: String,
    run: Run,
}

impl State {
    /// Whether the setup can run; what is wrong with what was typed, if it
    /// is more than a field left empty.
    pub fn check(&self) -> Result<Place, Option<String>> {
        let place = self.place.ok_or(None)?;
        let own: &[&String] = match place {
            Place::First => &[&self.network, &self.file_service],
            Place::Join => &[],
        };
        let wire = self.wire(place).map(|(_, value)| value);
        let shared = [&self.server, &self.domain, &self.organization, &self.admin];
        if own.iter().copied().chain(shared).chain(wire).any(|v| v.trim().is_empty()) || self.password.is_empty() {
            return Err(None);
        }
        if place == Place::First {
            network_number::read(&self.network).map_err(Some)?;
            if self.password != self.again {
                return Err((!self.again.is_empty()).then(|| t!("set-up-passwords-differ")));
            }
        }
        Ok(place)
    }

    /// What says which Ethernet the server comes to; nothing for a first
    /// server that hosts a NetHub.
    fn wire(&self, place: Place) -> Option<(&'static str, &String)> {
        match (self.attachment, place) {
            (Attachment::NetHub, Place::First) => None,
            (Attachment::NetHub, Place::Join) => Some(("hub", &self.hub)),
            (Attachment::Ethernet, Place::First | Place::Join) => Some(("adapter", &self.adapter)),
        }
    }

    /// The method that sets the server up, and its parameters.
    pub fn request(&self, place: Place) -> (&'static str, serde_json::Value) {
        let mut p = json!({
            "server": self.server.trim(),
            "domain": self.domain.trim(),
            "organization": self.organization.trim(),
            "admin": {"name": self.admin.trim(), "password": self.password},
        });
        let (method, own) = match place {
            Place::First => ("genesis.run", vec![("network", &self.network), ("fileService", &self.file_service)]),
            Place::Join => ("genesis.join", Vec::new()),
        };
        if let Some(o) = p.as_object_mut() {
            o.extend(own.into_iter().chain(self.wire(place)).map(|(k, v)| (k.to_string(), json!(v.trim()))));
            if !self.description.trim().is_empty() {
                o.insert("description".into(), json!(self.description.trim()));
            }
        }
        (method, p)
    }
}

/// Show the setup; returns the server's answer once genesis is done.
pub fn show(ui: &mut egui::Ui, conn: &mut Connection, st: &mut State) -> Option<Genesis> {
    let done = collect(conn, st);
    frame::title(ui, &t!("set-up-title", server = &conn.label), |_| {});
    let marked = match &st.run {
        Run::Refused { field, .. } => *field,
        Run::Editing | Run::Running(_) => None,
    };
    let running = matches!(st.run, Run::Running(_));
    frame::panels(ui, |ui| {
        ui.set_max_width(560.);
        ui.add_enabled_ui(!running, |ui| {
            let bad = |f: Field| marked == Some(f);
            // Nothing is filled in for the person: the hint is an example only.
            section(ui, &t!("set-up-network-panel"), "genesis-network", |ui| {
                ui.label(t!("set-up-place"));
                ui.vertical(|ui| {
                    ui.radio_value(&mut st.place, Some(Place::First), t!("set-up-place-first"));
                    ui.radio_value(&mut st.place, Some(Place::Join), t!("set-up-place-join"));
                });
                ui.end_row();
                let Some(place) = st.place else { return };
                widgets::row(ui, &t!("set-up-attachment"), |ui| {
                    ui.radio_value(&mut st.attachment, Attachment::NetHub, t!("set-up-attachment-nethub"));
                    ui.radio_value(&mut st.attachment, Attachment::Ethernet, t!("set-up-attachment-ethernet"));
                });
                match (st.attachment, place) {
                    (Attachment::NetHub, Place::First) => {}
                    (Attachment::NetHub, Place::Join) => field(ui, &t!("set-up-hub"), &mut st.hub, bad(Field::Hub), false),
                    (Attachment::Ethernet, Place::First | Place::Join) => {
                        st.adapters.keep(conn);
                        widgets::row(ui, &t!("set-up-adapter"), |ui| st.adapters.pick(ui, WIDE, &mut st.adapter));
                    }
                }
                match place {
                    Place::First => widgets::row(ui, &t!("set-up-network"), |ui| {
                        let marked = marking(ui, bad(Field::Network));
                        network_number::field(ui, &mut st.network, |t| marked(t).hint_text(t!("set-up-network-hint")).desired_width(WIDE));
                    }),
                    Place::Join => {}
                }
            });
            let Some(place) = st.place else { return };
            ui.add_space(10.);
            section(ui, &t!("set-up-server-panel"), "genesis-server", |ui| {
                field(ui, &t!("set-up-server"), &mut st.server, bad(Field::Server), false);
                field(ui, &t!("set-up-description"), &mut st.description, bad(Field::Description), false);
                field(ui, &t!("set-up-domain"), &mut st.domain, bad(Field::Domain), false);
                field(ui, &t!("set-up-organization"), &mut st.organization, bad(Field::Organization), false);
                let full = [st.server.trim(), st.domain.trim(), st.organization.trim()];
                widgets::row(ui, &t!("set-up-full-name"), |ui| {
                    if full.iter().all(|p| !p.is_empty()) {
                        ui.label(widgets::strong(ui, full.join(":")));
                    }
                });
            });
            ui.add_space(10.);
            let title = match place {
                Place::First => t!("set-up-admin-panel"),
                Place::Join => t!("set-up-join-admin-panel"),
            };
            section(ui, &title, "genesis-admin", |ui| {
                field(ui, &t!("set-up-admin"), &mut st.admin, bad(Field::Admin), false);
                field(ui, &t!("set-up-password"), &mut st.password, bad(Field::Password), true);
                if place == Place::First {
                    field(ui, &t!("set-up-password-again"), &mut st.again, false, true);
                    field(ui, &t!("set-up-file-service"), &mut st.file_service, bad(Field::FileService), false);
                }
            });
        });
        if let Run::Refused { why, .. } = &st.run {
            widgets::warning(ui, why);
        }
        ui.horizontal(|ui| {
            let ready = st.check();
            let go = ui.add_enabled(ready.is_ok() && !running, widgets::primary_button(ui, &t!("set-up-set-up"), false));
            if let (true, Ok(place)) = (go.clicked(), &ready) {
                let (method, params) = st.request(*place);
                st.run = Run::Running(conn.change(t!("set-up-done"), method, params));
            }
            if running {
                ui.spinner();
                widgets::quiet(ui, t!("set-up-setting-up"));
            } else if let Err(Some(why)) = ready {
                widgets::quiet(ui, why);
            }
        });
    });
    done
}

fn section(ui: &mut egui::Ui, title: &str, id: &str, content: impl FnOnce(&mut egui::Ui)) {
    frame::panel(ui, title, |_| {}, |ui| frame::padded(ui, |ui| widgets::form(ui, id, content)));
}

const WIDE: f32 = 380.;

/// Colors a box the server refused.
fn marking(ui: &egui::Ui, marked: bool) -> impl FnOnce(egui::TextEdit) -> egui::TextEdit {
    let color = marked.then(|| style::error(ui.visuals()).gamma_multiply(0.25));
    move |edit| match color {
        Some(c) => edit.background_color(c),
        None => edit,
    }
}

fn field(ui: &mut egui::Ui, label: &str, value: &mut String, marked: bool, password: bool) {
    widgets::row(ui, label, |ui| {
        let marked = marking(ui, marked);
        ui.add(marked(widgets::text_edit(value)).desired_width(WIDE).password(password));
    });
}

/// Take the answers that have come.
fn collect(conn: &Connection, st: &mut State) -> Option<Genesis> {
    let Run::Running(id) = st.run else { return None };
    let r = conn.answer(id)?;
    match r.map_err(|e| refusal(&e)).and_then(|v| model::parse::<Genesis>("genesis", v).map_err(|why| (None, why))) {
        Ok(g) => {
            st.run = Run::Editing;
            st.password.clear();
            st.again.clear();
            Some(g)
        }
        Err((field, why)) => {
            st.run = Run::Refused { field, why };
            None
        }
    }
}

fn refusal(e: &Error) -> (Option<Field>, String) {
    match e {
        Error::Fault(f) => (f.field.as_deref().and_then(Field::from_server), f.message.clone()),
        Error::Unreachable(_) | Error::LoggedOff(_) | Error::Refused { .. } | Error::Protocol(_) => (None, e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filled() -> State {
        State {
            place: Some(Place::First),
            network: "1-34".into(),
            server: "Drongo".into(),
            domain: "Engineering".into(),
            organization: "Xerox".into(),
            admin: "Alice Ames".into(),
            password: "pw".into(),
            again: "pw".into(),
            file_service: "Drongo".into(),
            ..State::default()
        }
    }

    #[test]
    fn genesis_waits_for_every_field_but_the_optional_ones_and_matching_passwords() {
        assert_eq!(filled().check(), Ok(Place::First));
        let mut s = filled();
        s.domain = "  ".into();
        assert_eq!(s.check(), Err(None));
        let mut s = filled();
        s.again = "other".into();
        assert_eq!(s.check(), Err(Some(t!("set-up-passwords-differ"))));
    }

    #[test]
    fn genesis_sends_the_network_number_as_typed_for_the_server_to_read() {
        let (method, p) = filled().request(Place::First);
        assert_eq!(method, "genesis.run");
        assert_eq!(p["network"], "1-34");
        assert_eq!(p["admin"]["name"], "Alice Ames");
        assert_eq!(p["fileService"], "Drongo");
        assert!(p.get("processor").is_none(), "the server makes up its own processor number");
        assert!(p.get("description").is_none(), "left out unless given");
    }

    #[test]
    fn a_server_that_joins_a_network_gives_its_nethub_and_no_network_number_file_service_or_second_password() {
        assert_eq!(State::default().check(), Err(None), "neither is chosen for the person");
        let mut s = State { place: Some(Place::Join), network: String::new(), again: String::new(), file_service: String::new(), ..filled() };
        assert_eq!(s.check(), Err(None));
        s.hub = " songbird:3333 ".into();
        assert_eq!(s.check(), Ok(Place::Join));
        let (method, p) = s.request(Place::Join);
        assert_eq!((method, &p["hub"]), ("genesis.join", &json!("songbird:3333")));
        assert!(p.get("network").is_none() && p.get("fileService").is_none());
    }

    #[test]
    fn a_server_on_ethernet_gives_its_adapter_first_or_not_and_no_nethub() {
        for (place, method) in [(Place::First, "genesis.run"), (Place::Join, "genesis.join")] {
            let mut s = State { place: Some(place), attachment: Attachment::Ethernet, hub: "songbird:3333".into(), ..filled() };
            assert_eq!(s.check(), Err(None), "an adapter is to be chosen");
            s.adapter = "eth0".into();
            assert_eq!(s.check(), Ok(place));
            let (sent, p) = s.request(place);
            assert_eq!((sent, &p["adapter"]), (method, &json!("eth0")));
            assert!(p.get("hub").is_none());
        }
        assert!(filled().request(Place::First).1.get("adapter").is_none(), "a first server hosts a NetHub unless told");
    }

    #[test]
    fn a_field_the_server_refuses_is_marked_by_its_name() {
        assert_eq!(Field::from_server("network"), Some(Field::Network));
        assert_eq!(Field::from_server("admin.password"), Some(Field::Password));
        assert_eq!(Field::from_server("colour"), None);
    }
}
