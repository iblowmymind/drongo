//! Genesis: the first setup of a server whose prefix is empty, as the
//! SDS genesis utility does it.  Until it is done the server answers
//! nothing but `genesis.*`, so this page stands in for all the others.
//!
//! The server reads every field, network number formats included; the
//! page only checks that nothing is left empty and that the two passwords
//! agree, and marks the field the server names when it refuses one.

use crate::client::{Error, FaultKind};
use crate::fleet::{Connection, Purpose};
use crate::model::{self, Genesis, NetworkNumber};
use crate::ui::{kit, style, widgets};
use eframe::egui;
use serde_json::json;

/// One field of the form, by the name the server gives it in a fault's
/// `data.field`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Network,
    Server,
    Domain,
    Organization,
    Admin,
    Password,
    FileService,
    Processor,
    Description,
}

impl Field {
    pub fn from_server(name: &str) -> Option<Field> {
        Some(match name {
            "network" => Field::Network,
            "server" => Field::Server,
            "domain" => Field::Domain,
            "organization" => Field::Organization,
            "admin" | "admin.name" => Field::Admin,
            "password" | "admin.password" => Field::Password,
            "fileService" => Field::FileService,
            "processor" => Field::Processor,
            "description" => Field::Description,
            _ => return None,
        })
    }
}

/// The network number as the server reads what was typed so far.
#[derive(Debug, Default)]
enum Preview {
    #[default]
    Idle,
    /// Asked about this text.
    Asked { text: String, id: u64 },
    Shown { text: String, read: Result<NetworkNumber, String> },
    /// The server cannot read numbers ahead of `genesis.run`.
    Unoffered,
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
    pub network: String,
    pub server: String,
    pub description: String,
    pub domain: String,
    pub organization: String,
    pub admin: String,
    pub password: String,
    pub again: String,
    pub file_service: String,
    /// Needed only on a host without an Ethernet ID of its own.
    pub processor: String,
    preview: Preview,
    run: Run,
}

impl State {
    /// What is missing before the setup can run, if anything.
    pub fn missing(&self) -> Option<&'static str> {
        let empty = [
            (&self.network, "the network number"),
            (&self.server, "the server's name"),
            (&self.domain, "the domain"),
            (&self.organization, "the organization"),
            (&self.admin, "the administrator's name"),
            (&self.file_service, "the administrator's file service"),
        ];
        if let Some((_, what)) = empty.iter().find(|(v, _)| v.trim().is_empty()) {
            return Some(what);
        }
        if self.password.is_empty() {
            return Some("the administrator's password");
        }
        if self.password != self.again {
            return Some("the same password twice");
        }
        None
    }

    /// `genesis.run`'s parameters.
    pub fn params(&self) -> serde_json::Value {
        let mut p = json!({
            "network": self.network.trim(),
            "server": self.server.trim(),
            "domain": self.domain.trim(),
            "organization": self.organization.trim(),
            "admin": {"name": self.admin.trim(), "password": self.password},
            "fileService": self.file_service.trim(),
        });
        if let Some(o) = p.as_object_mut() {
            for (key, v) in [("processor", &self.processor), ("description", &self.description)] {
                if !v.trim().is_empty() {
                    o.insert(key.into(), json!(v.trim()));
                }
            }
        }
        p
    }
}

/// Show the setup; returns the server's answer once genesis is done.
pub fn show(ui: &mut egui::Ui, conn: &mut Connection, st: &mut State) -> Option<Genesis> {
    let done = collect(conn, st);
    preview(conn, st);
    kit::header(ui, &format!("Set Up {}", conn.label), &conn.endpoint.address, |_| {});
    widgets::page(ui, |ui| {
        widgets::card(ui, "This server has not been set up", |ui| {
            widgets::hint(ui, "Its prefix is empty, so it has no name, network or administrator yet, and answers nothing else until it has. Give them here, as the genesis utility asks for them. The administrator is made an administrator of the domain and organization, and their home file service gets a volume of that name here.");
        });
        ui.add_space(style::GAP);
        let marked = match &st.run {
            Run::Refused { field, .. } => *field,
            Run::Editing | Run::Running(_) => None,
        };
        let running = matches!(st.run, Run::Running(_));
        widgets::card(ui, "Genesis", |ui| {
            ui.add_enabled_ui(!running, |ui| {
                widgets::form(ui, "genesis", |ui| {
                    field(ui, "Network number", &mut st.network, "1-34 or 1034", marked == Some(Field::Network), false);
                    let named = st.server.clone();
                    field(ui, "Server name", &mut st.server, "Drongo", marked == Some(Field::Server), false);
                    // The home file service follows the server's name until it is changed.
                    if st.file_service.is_empty() || st.file_service == named {
                        st.file_service.clone_from(&st.server);
                    }
                    field(ui, "Description", &mut st.description, "optional, at most 100 characters", marked == Some(Field::Description), false);
                    field(ui, "Domain", &mut st.domain, "Engineering", marked == Some(Field::Domain), false);
                    field(ui, "Organization", &mut st.organization, "Xerox", marked == Some(Field::Organization), false);
                    field(ui, "Administrator", &mut st.admin, "Alice Ames", marked == Some(Field::Admin), false);
                    field(ui, "Password", &mut st.password, "", marked == Some(Field::Password), true);
                    field(ui, "Password again", &mut st.again, "", false, true);
                    field(ui, "Home file service", &mut st.file_service, "this server, or another", marked == Some(Field::FileService), false);
                    field(ui, "Processor number", &mut st.processor, "only without an Ethernet ID", marked == Some(Field::Processor), false);
                });
            });
            ui.add_space(style::GAP);
            match &st.preview {
                Preview::Shown { read: Ok(n), .. } => {
                    widgets::quiet(ui, format!("Network number {} ({:o}B, {:X}H)", n.text, n.network, n.network));
                }
                Preview::Shown { read: Err(why), .. } => widgets::warning(ui, why),
                Preview::Idle | Preview::Asked { .. } | Preview::Unoffered => {}
            }
            let full = [st.server.trim(), st.domain.trim(), st.organization.trim()];
            if full.iter().all(|p| !p.is_empty()) {
                widgets::quiet(ui, format!("This server will be {}", full.join(":")));
            }
            if let Run::Refused { why, .. } = &st.run {
                widgets::warning(ui, why);
            }
            ui.add_space(style::GAP);
            ui.horizontal(|ui| {
                let missing = st.missing();
                let go = ui.add_enabled(missing.is_none() && !running, widgets::primary_button(ui, "Set Up Server", false));
                if go.clicked() {
                    let id = conn.ask("genesis.run", st.params(), Purpose::Change);
                    st.run = Run::Running(id);
                }
                if running {
                    ui.spinner();
                    widgets::quiet(ui, "Setting up…");
                } else if let Some(what) = missing {
                    widgets::quiet(ui, format!("Give {what}."));
                }
            });
        });
    });
    done
}

fn field(ui: &mut egui::Ui, label: &str, value: &mut String, hint: &str, marked: bool, password: bool) {
    widgets::row(ui, label, |ui| {
        let mut edit = widgets::text_edit(value).hint_text(hint).desired_width(280.).password(password);
        if marked {
            edit = edit.background_color(style::error(ui.visuals()).gamma_multiply(0.25));
        }
        ui.add(edit);
    });
}

/// Take the answers that have come.
fn collect(conn: &Connection, st: &mut State) -> Option<Genesis> {
    if let Preview::Asked { text, id } = &st.preview {
        if let Some(r) = conn.answer(*id) {
            st.preview = match r {
                Ok(v) => Preview::Shown { text: text.clone(), read: model::parse("genesis.parseNetwork", v) },
                Err(Error::Fault(f)) if f.kind == FaultKind::NoMethod => Preview::Unoffered,
                Err(e) => Preview::Shown { text: text.clone(), read: Err(e.to_string()) },
            };
        }
    }
    let Run::Running(id) = st.run else { return None };
    let r = conn.answer(id)?;
    match r.map_err(|e| refusal(&e)).and_then(|v| model::parse::<Genesis>("genesis.run", v).map_err(|why| (None, why))) {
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
        Error::Unreachable(_) | Error::Unauthorized | Error::Protocol(_) => (None, e.to_string()),
    }
}

/// Ask the server to read the network number whenever it changes.
fn preview(conn: &mut Connection, st: &mut State) {
    let text = st.network.trim().to_string();
    let asked = match &st.preview {
        Preview::Unoffered | Preview::Asked { .. } => return,
        Preview::Idle => None,
        Preview::Shown { text, .. } => Some(text.clone()),
    };
    if text.is_empty() {
        st.preview = Preview::Idle;
    } else if asked.as_deref() != Some(text.as_str()) {
        let id = conn.ask("genesis.parseNetwork", json!({"text": text}), Purpose::Query);
        st.preview = Preview::Asked { text, id };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filled() -> State {
        State {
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
        assert_eq!(s.missing(), Some("the domain"));
        let mut s = filled();
        s.again = "other".into();
        assert_eq!(s.missing(), Some("the same password twice"));
    }

    #[test]
    fn genesis_sends_the_network_number_as_typed_for_the_server_to_read() {
        let p = filled().params();
        assert_eq!(p["network"], "1-34");
        assert_eq!(p["admin"]["name"], "Alice Ames");
        assert_eq!(p["fileService"], "Drongo");
        assert!(p.get("processor").is_none() && p.get("description").is_none(), "left out unless given");
    }

    #[test]
    fn a_field_the_server_refuses_is_marked_by_its_name() {
        assert_eq!(Field::from_server("network"), Some(Field::Network));
        assert_eq!(Field::from_server("admin.password"), Some(Field::Password));
        assert_eq!(Field::from_server("colour"), None);
    }
}
