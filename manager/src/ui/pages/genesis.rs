//! Genesis: the first setup of a server whose prefix is empty, as the
//! SDS genesis utility does it.  Until it is done the server answers
//! nothing but `genesis.*`, so this page stands in for all the others.
//!
//! The page checks that nothing is left empty, that the network number is
//! one and that the two passwords agree; the server reads the fields, and marks the field the server names when it refuses one.

use crate::client::Error;
use crate::fleet::Connection;
use crate::model::{self, Genesis};
use crate::ui::{frame, network_number, style, widgets};
use eframe::egui;
use serde_json::json;

/// Whether the server begins its network or comes to one that has servers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    First,
    Join,
}

/// One field of the form, by the name the server gives it in a fault's
/// `data.field`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Hub,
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

#[derive(Debug, Default)]
pub struct State {
    pub place: Option<Place>,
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
    /// What is missing before the setup can run, if anything, as the
    /// sentence that asks for it.
    pub fn missing(&self) -> Option<String> {
        let Some(place) = self.place else { return Some(t!("genesis-give-place")) };
        let where_it_goes = match place {
            Place::First => (&self.network, t_id!("genesis-give-network")),
            Place::Join => (&self.hub, t_id!("genesis-give-hub")),
        };
        let mut wanted = vec![
            where_it_goes,
            (&self.server, t_id!("genesis-give-server")),
            (&self.domain, t_id!("genesis-give-domain")),
            (&self.organization, t_id!("genesis-give-organization")),
            (&self.admin, t_id!("genesis-give-admin")),
        ];
        if place == Place::First {
            wanted.push((&self.file_service, t_id!("genesis-give-file-service")));
        }
        if let Some((_, id)) = wanted.iter().find(|(v, _)| v.trim().is_empty()) {
            return Some(crate::i18n::text(id, None));
        }
        if self.password.is_empty() {
            return Some(t!("genesis-give-password"));
        }
        match place {
            Place::First => match network_number::read(&self.network) {
                Err(why) => Some(why),
                Ok(_) => (self.password != self.again).then(|| t!("genesis-give-password-twice")),
            },
            Place::Join => None,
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
            Place::Join => ("genesis.join", vec![("hub", &self.hub)]),
        };
        if let Some(o) = p.as_object_mut() {
            o.extend(own.into_iter().map(|(k, v)| (k.to_string(), json!(v.trim()))));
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
    frame::title(ui, &t!("genesis-title", server = &conn.label), |_| {});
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
            section(ui, &t!("genesis-network-panel"), "genesis-network", |ui| {
                widgets::row(ui, &t!("genesis-place"), |ui| {
                    ui.vertical(|ui| {
                        ui.radio_value(&mut st.place, Some(Place::First), t!("genesis-place-first"));
                        ui.radio_value(&mut st.place, Some(Place::Join), t!("genesis-place-join"));
                    })
                });
                match st.place {
                    Some(Place::First) => widgets::row(ui, &t!("genesis-network"), |ui| {
                        let marked = marking(ui, bad(Field::Network));
                        network_number::field(ui, &mut st.network, |t| marked(t).hint_text(t!("genesis-network-hint")).desired_width(WIDE));
                    }),
                    Some(Place::Join) => field(ui, &t!("genesis-hub"), &mut st.hub, bad(Field::Hub), false),
                    None => {}
                }
            });
            let Some(place) = st.place else { return };
            ui.add_space(10.);
            section(ui, &t!("genesis-server-panel"), "genesis-server", |ui| {
                field(ui, &t!("genesis-server"), &mut st.server, bad(Field::Server), false);
                field(ui, &t!("genesis-description"), &mut st.description, bad(Field::Description), false);
                field(ui, &t!("genesis-domain"), &mut st.domain, bad(Field::Domain), false);
                field(ui, &t!("genesis-organization"), &mut st.organization, bad(Field::Organization), false);
                let full = [st.server.trim(), st.domain.trim(), st.organization.trim()];
                widgets::row(ui, &t!("genesis-full-name"), |ui| {
                    if full.iter().all(|p| !p.is_empty()) {
                        ui.label(widgets::strong(ui, full.join(":")));
                    }
                });
            });
            ui.add_space(10.);
            let title = match place {
                Place::First => t!("genesis-admin-panel"),
                Place::Join => t!("genesis-join-admin-panel"),
            };
            section(ui, &title, "genesis-admin", |ui| {
                field(ui, &t!("genesis-admin"), &mut st.admin, bad(Field::Admin), false);
                field(ui, &t!("genesis-password"), &mut st.password, bad(Field::Password), true);
                if place == Place::First {
                    field(ui, &t!("genesis-password-again"), &mut st.again, false, true);
                    field(ui, &t!("genesis-file-service"), &mut st.file_service, bad(Field::FileService), false);
                }
            });
        });
        if let Run::Refused { why, .. } = &st.run {
            widgets::warning(ui, why);
        }
        ui.horizontal(|ui| {
            let missing = st.missing();
            let go = ui.add_enabled(missing.is_none() && !running, widgets::primary_button(ui, &t!("genesis-set-up"), false));
            if let (true, Some(place)) = (go.clicked(), st.place) {
                let (method, params) = st.request(place);
                st.run = Run::Running(conn.change(t!("genesis-done"), method, params));
            }
            if running {
                ui.spinner();
                widgets::quiet(ui, t!("genesis-setting-up"));
            } else if let Some(what) = missing {
                widgets::quiet(ui, what);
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
        Error::Unreachable(_) | Error::LoggedOff(_) | Error::Refused(_) | Error::Protocol(_) => (None, e.to_string()),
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
        assert_eq!(filled().missing(), None);
        let mut s = filled();
        s.domain = "  ".into();
        assert_eq!(s.missing(), Some(t!("genesis-give-domain")));
        let mut s = filled();
        s.again = "other".into();
        assert_eq!(s.missing(), Some(t!("genesis-give-password-twice")));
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
        assert_eq!(State::default().missing(), Some(t!("genesis-give-place")), "neither is chosen for the person");
        let mut s = State { place: Some(Place::Join), network: String::new(), again: String::new(), file_service: String::new(), ..filled() };
        assert_eq!(s.missing(), Some(t!("genesis-give-hub")));
        s.hub = " songbird:3333 ".into();
        assert_eq!(s.missing(), None);
        let (method, p) = s.request(Place::Join);
        assert_eq!((method, &p["hub"]), ("genesis.join", &json!("songbird:3333")));
        assert!(p.get("network").is_none() && p.get("fileService").is_none());
    }

    #[test]
    fn a_field_the_server_refuses_is_marked_by_its_name() {
        assert_eq!(Field::from_server("network"), Some(Field::Network));
        assert_eq!(Field::from_server("admin.password"), Some(Field::Password));
        assert_eq!(Field::from_server("colour"), None);
    }
}
