//! The PC File Service: the directories PCs may use, the PCs connected
//! with the files they have open, what they did, and the name they call
//! the service by.

use super::super::grid::{Col, Grid};
use super::super::kit::{self, Fetch, Here, Sort};
use super::super::{frame, widgets};
use crate::fleet::Allowed;
use crate::model::{split_version, NetShare, PcFile, PcRights, PcSession, PcfsStatistics, PcfsStatus, Statistic, VolumeState};
use eframe::egui;
use serde_json::{json, Value};
use std::time::Duration;

/// The most a session limit, a service's name and a password may be.
const MOST_SESSIONS: u32 = 20;
const MAX_NAME: usize = 15;
const MAX_PASSWORD: usize = 8;

const RIGHTS: &[&str] = &["read", "write", "readWrite", "writeCreate", "readWriteCreate"];

/// The permissions' label, by the word the server has for them.
fn rights_label(word: &str) -> String {
    match word {
        "read" => t!("pc-file-service-rights-read"),
        "write" => t!("pc-file-service-rights-write"),
        "readWrite" => t!("pc-file-service-rights-read-write"),
        "writeCreate" => t!("pc-file-service-rights-write-create"),
        "readWriteCreate" => t!("pc-file-service-rights-read-write-create"),
        other => other.to_string(),
    }
}

const fn rights_word(r: PcRights) -> &'static str {
    match r {
        PcRights::Read => "read",
        PcRights::Write => "write",
        PcRights::ReadWrite => "readWrite",
        PcRights::WriteCreate => "writeCreate",
        PcRights::ReadWriteCreate => "readWriteCreate",
    }
}

/// What the statistics count, by the name the server gives it.
fn operation_label(name: &str) -> String {
    match name {
        "Start Connection" => t!("pc-file-service-operation-connections"),
        "Open" => t!("pc-file-service-operation-opened"),
        "List" => t!("pc-file-service-operation-listed"),
        "Create" => t!("pc-file-service-operation-created"),
        "Delete" => t!("pc-file-service-operation-deleted"),
        "Store" => t!("pc-file-service-operation-written"),
        "Retrieval" => t!("pc-file-service-operation-read"),
        other => other.to_string(),
    }
}

/// Where a file is, "Volume: Drawer/Folder", without the names' domain
/// and versions.
fn place(volume: &str, pathname: &str) -> String {
    let path: Vec<&str> = pathname.split('/').map(|p| split_version(p).0).collect();
    format!("{}: {}", volume.split(':').next().unwrap_or(volume), path.join("/"))
}

/// What becomes of a net share's password.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Password {
    #[default]
    None,
    Set,
    /// The one it has, which the server never gives back.
    Keep,
}

/// A net share as added, or as changed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Edit {
    /// The share changed; None for a new one.
    was: Option<NetShare>,
    volume: String,
    pathname: String,
    name: String,
    rights: String,
    password: Password,
    typed: String,
}

impl Edit {
    fn new(volume: String) -> Edit {
        Edit { volume, rights: rights_word(PcRights::default()).into(), ..Edit::default() }
    }

    fn of(s: &NetShare) -> Edit {
        Edit {
            was: Some(s.clone()),
            rights: rights_word(s.rights).into(),
            password: if s.password { Password::Keep } else { Password::None },
            ..Edit::default()
        }
    }

    fn complete(&self) -> bool {
        let place = self.was.is_some() || !self.volume.is_empty() && !self.pathname.trim().is_empty();
        place && (self.password != Password::Set || (1..=MAX_PASSWORD).contains(&self.typed.len()))
    }

    fn json(&self) -> Value {
        let mut p = match &self.was {
            Some(s) => json!({"name": s.name, "rights": self.rights}),
            None => json!({"volume": self.volume, "pathname": self.pathname.trim(), "name": self.name.trim(), "rights": self.rights}),
        };
        let password = match self.password {
            Password::None => Some(""),
            Password::Set => Some(self.typed.as_str()),
            Password::Keep => None,
        };
        if let (Some(w), Some(o)) = (password, p.as_object_mut()) {
            o.insert("password".into(), json!(w));
        }
        p
    }
}

/// The name PCs call the service by, and how many may use it at once.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Settings {
    name: String,
    limit: String,
}

impl Settings {
    fn of(s: &PcfsStatus) -> Settings {
        Settings { name: s.name.clone().unwrap_or_default(), limit: s.session_limit.map(|n| n.to_string()).unwrap_or_default() }
    }

    fn limit(&self) -> Option<u32> {
        self.limit.trim().parse().ok().filter(|n| (1..=MOST_SESSIONS).contains(n))
    }

    fn complete(&self) -> bool {
        (1..=MAX_NAME).contains(&self.name.trim().len()) && self.limit().is_some()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Shares,
    Sessions,
    Files,
    Statistics,
}

#[derive(Default)]
pub struct State {
    status: Fetch<PcfsStatus>,
    stale: bool,
    tab: Tab,
    share_sort: Sort,
    session_sort: Sort,
    file_sort: Sort,
    /// The net share chosen, by name, and the open file, by its place.
    share: Option<String>,
    file: Option<String>,
    settings: kit::Draft<Settings>,
    editing: Option<Edit>,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    super::services::title(ui, here, "PCFS", &t!("page-names-pc-files"), |ui, here| {
        if here.button(ui, "pcfs.share.add", &t!("pc-file-service-add-ask")) {
            st.editing = Some(Edit::new(online(here).into_iter().next().unwrap_or_default()));
        }
    });
    let allowed = here.allowed("pcfs.status");
    if allowed != Allowed::Yes {
        frame::padded(ui, |ui| kit::unavailable(ui, allowed));
        return;
    }
    if st.stale && here.settled() {
        st.status.expire();
        st.stale = false;
    }
    st.status.keep_fresh(here.conn, "pcfs.status", json!({}), Duration::from_secs(5));
    let Some(s) = st.status.ok().cloned() else {
        frame::padded(ui, |ui| {
            st.status.show(ui);
        });
        return;
    };
    here.status.push(t!("pc-file-service-status-shares", count = s.shares.len()));
    here.status.push(t!("pc-file-service-status-sessions", count = s.sessions.len()));
    let tabs = [
        frame::Tab::new(Tab::Shares, t!("pc-file-service-shares")).count(s.shares.len()),
        frame::Tab::new(Tab::Sessions, t!("pc-file-service-sessions")).count(s.sessions.len()),
        frame::Tab::new(Tab::Files, t!("pc-file-service-files")).count(s.open_files.len()),
        frame::Tab::new(Tab::Statistics, t!("pc-file-service-statistics")),
    ];
    frame::tabs(ui, &tabs, &mut st.tab);
    match st.tab {
        Tab::Shares => share_list(ui, here, st, &s),
        Tab::Sessions => session_list(ui, st, &s.sessions),
        Tab::Files => file_list(ui, here, st, &s.open_files),
        Tab::Statistics => statistics(ui, here, st, s.statistics.as_ref()),
    }
    share_dialog(ui.ctx(), here, st);
}

/// The volumes a directory can be offered from.
fn online(here: &Here) -> Vec<String> {
    here.snap.volumes.iter().flatten().filter(|v| v.state == VolumeState::Online).map(|v| v.name.clone()).collect()
}

fn share_list(ui: &mut egui::Ui, here: &mut Here, st: &mut State, s: &PcfsStatus) {
    let mut rows: Vec<&NetShare> = s.shares.iter().collect();
    st.share_sort.apply(&mut rows, |x, col| match col {
        0 => kit::text_key(&x.name),
        1 => kit::text_key(&place(&x.volume, &x.pathname)),
        2 => kit::text_key(rights_word(x.rights)),
        3 => kit::SortKey::Number(f64::from(u8::from(x.password))),
        _ => kit::text_key(&x.users.join(", ")),
    });
    let selected = rows.iter().position(|x| st.share.as_ref() == Some(&x.name));
    let chosen = selected.and_then(|i| rows.get(i)).copied();
    frame::bar(ui, |ui| {
        if here.button_when(ui, chosen.is_some(), "pcfs.share.change", &t!("pc-file-service-change-ask")) {
            st.editing = chosen.map(Edit::of);
        }
        if here.button_when(ui, chosen.is_some(), "pcfs.share.remove", &t!("pc-file-service-remove-ask")) {
            if let Some(x) = chosen {
                let text = t!("pc-file-service-remove-text", name = &x.name, count = x.users.len());
                here.confirm(&t!("pc-file-service-remove-title"), text, &t!("pc-file-service-remove-button"), true, t!("pc-file-service-removed", name = &x.name), vec![("pcfs.share.remove", json!({"name": x.name}))]);
                st.stale = true;
            }
        }
    });
    frame::pane(ui, frame::At::Bottom, "pc-file-service-settings", 120., |ui| settings_pane(ui, here, st, s));
    if rows.is_empty() {
        return kit::nothing(ui, &t!("pc-file-service-no-shares"));
    }
    let columns = [Col::new(t!("pc-file-service-col-name"), 150.), Col::rest(t!("pc-file-service-col-directory")), Col::new(t!("pc-file-service-col-rights"), 150.), Col::new(t!("pc-file-service-col-password"), 84.), Col::new(t!("pc-file-service-col-users"), 200.)];
    let clicked = Grid::new("pc-file-service-shares", &columns).sort(&mut st.share_sort).selected(selected).show(ui, rows.len(), |r, col, ui| {
        let Some(x) = rows.get(r) else { return };
        match col {
            0 => drop(ui.label(widgets::strong(ui, &x.name))),
            1 => drop(ui.label(place(&x.volume, &x.pathname))),
            2 => drop(ui.label(rights_label(rights_word(x.rights)))),
            3 if x.password => drop(ui.label(t!("pc-file-service-password-yes"))),
            3 => drop(widgets::quiet(ui, t!("pc-file-service-password-no"))),
            _ => drop(ui.label(x.users.join(", "))),
        }
    });
    if let Some(x) = clicked.row.and_then(|r| rows.get(r)) {
        st.share = Some(x.name.clone());
    }
}

fn settings_pane(ui: &mut egui::Ui, here: &mut Here, st: &mut State, s: &PcfsStatus) {
    st.settings.follow("pcfs", Settings::of(s));
    let may = here.may("pcfs.set");
    let complete = st.settings.now.complete();
    let save = frame::band(ui, &t!("pc-file-service-settings"), |ui| frame::right(ui, |ui| st.settings.buttons(ui, may && complete)));
    if save {
        let e = &st.settings.now;
        let params = json!({"name": e.name.trim(), "sessionLimit": e.limit()});
        // A service that runs starts again under them.
        if s.sessions.is_empty() {
            here.change(t!("pc-file-service-saved-settings"), "pcfs.set", params);
        } else {
            here.confirm(&t!("pc-file-service-settings-title"), t!("pc-file-service-settings-text", count = s.sessions.len()), &t!("pc-file-service-settings-button"), true, t!("pc-file-service-saved-settings"), vec![("pcfs.set", params)]);
        }
        st.stale = true;
    }
    let e = &mut st.settings.now;
    frame::padded(ui, |ui| {
        ui.add_enabled_ui(may, |ui| {
            widgets::form(ui, "pc-file-service-settings-form", |ui| {
                widgets::row(ui, &t!("pc-file-service-row-name"), |ui| ui.add(widgets::text_edit(&mut e.name).char_limit(MAX_NAME).desired_width(200.)));
                widgets::row(ui, &t!("pc-file-service-row-limit"), |ui| ui.add(widgets::text_edit(&mut e.limit).hint_text(t!("pc-file-service-limit-hint", most = MOST_SESSIONS)).desired_width(80.)));
            });
        });
    });
}

fn session_list(ui: &mut egui::Ui, st: &mut State, sessions: &[PcSession]) {
    if sessions.is_empty() {
        return kit::nothing(ui, &t!("pc-file-service-no-sessions"));
    }
    let mut rows: Vec<&PcSession> = sessions.iter().collect();
    st.session_sort.apply(&mut rows, |x, col| match col {
        0 => kit::text_key(&x.name),
        1 => kit::SortKey::Number(x.start as f64),
        _ => kit::SortKey::Number(x.last as f64),
    });
    let columns = [Col::rest(t!("pc-file-service-col-pc")), Col::new(t!("pc-file-service-col-start"), 180.), Col::new(t!("pc-file-service-col-last"), 180.)];
    Grid::new("pc-file-service-sessions", &columns).sort(&mut st.session_sort).show(ui, rows.len(), |r, col, ui| {
        let Some(x) = rows.get(r) else { return };
        match col {
            0 => drop(ui.label(widgets::strong(ui, &x.name))),
            1 => drop(ui.label(kit::when(x.start))),
            _ => drop(ui.label(kit::when(x.last))),
        }
    });
}

fn file_list(ui: &mut egui::Ui, here: &mut Here, st: &mut State, files: &[PcFile]) {
    let mut rows: Vec<(String, &PcFile)> = files.iter().map(|f| (place(&f.volume, &f.pathname), f)).collect();
    st.file_sort.apply(&mut rows, |(at, f), col| match col {
        0 => kit::text_key(at),
        1 => kit::SortKey::Number(f.locks as f64),
        _ => kit::text_key(&f.users.join(", ")),
    });
    let selected = rows.iter().position(|(at, _)| st.file.as_ref() == Some(at));
    let chosen = selected.and_then(|i| rows.get(i));
    frame::bar(ui, |ui| {
        if here.button_when(ui, chosen.is_some(), "pcfs.file.close", &t!("pc-file-service-close-ask")) {
            if let Some((at, f)) = chosen {
                here.confirm(&t!("pc-file-service-close-title"), t!("pc-file-service-close-text", name = at, users = f.users.join(", ")), &t!("pc-file-service-close-button"), true, t!("pc-file-service-closed", name = at), vec![("pcfs.file.close", json!({"volume": f.volume, "pathname": f.pathname}))]);
                st.stale = true;
            }
        }
    });
    if rows.is_empty() {
        return kit::nothing(ui, &t!("pc-file-service-no-files"));
    }
    let columns = [Col::rest(t!("pc-file-service-col-file")), Col::new(t!("pc-file-service-col-locks"), 80.).right(), Col::new(t!("pc-file-service-col-users"), 240.)];
    let clicked = Grid::new("pc-file-service-files", &columns).sort(&mut st.file_sort).selected(selected).show(ui, rows.len(), |r, col, ui| {
        let Some((at, f)) = rows.get(r) else { return };
        match col {
            0 => drop(ui.label(widgets::strong(ui, at)).on_hover_text(at)),
            1 => drop(ui.label(f.locks.to_string())),
            _ => drop(ui.label(f.users.join(", "))),
        }
    });
    if let Some((at, _)) = clicked.row.and_then(|r| rows.get(r)) {
        st.file = Some(at.clone());
    }
}

fn statistics(ui: &mut egui::Ui, here: &mut Here, st: &mut State, s: Option<&PcfsStatistics>) {
    let Some(s) = s else { return kit::nothing(ui, &t!("pc-file-service-no-statistics")) };
    frame::bar(ui, |ui| {
        if here.button(ui, "pcfs.statistics.reset", &t!("pc-file-service-reset")) {
            here.change(t!("pc-file-service-reset-done"), "pcfs.statistics.reset", json!({}));
            st.stale = true;
        }
        widgets::quiet(ui, t!("pc-file-service-since", time = kit::when(s.since)));
    });
    ui.add_space(10.);
    // Until a session has ended there are no lengths.
    let length = |secs: i64| s.shortest.map(|_| kit::duration(secs)).unwrap_or_default();
    let sessions = [
        (t!("pc-file-service-sessions-ended"), kit::count(s.sessions as f64)),
        (t!("pc-file-service-shortest"), s.shortest.map(kit::duration).unwrap_or_default()),
        (t!("pc-file-service-longest"), length(s.longest)),
        (t!("pc-file-service-average"), length(s.average)),
    ];
    let done: Vec<(String, String)> = s.operations.iter().map(|x: &Statistic| (operation_label(&x.name), kit::count(x.value as f64))).collect();
    frame::panels(ui, |ui| {
        frame::row_of(ui, 2, |ui, n| match n {
            0 => figures(ui, "pc-file-service-operations", &t!("pc-file-service-operations"), &done),
            _ => figures(ui, "pc-file-service-lengths", &t!("pc-file-service-sessions"), &sessions),
        });
    });
}

fn figures(ui: &mut egui::Ui, id: &str, title: &str, rows: &[(String, String)]) {
    frame::panel(ui, title, |_| {}, |ui| {
        let columns = [Col::rest(t!("pc-file-service-col-what")), Col::new(t!("pc-file-service-col-value"), 120.).right()];
        Grid::new(id, &columns).fit(f32::INFINITY).show(ui, rows.len(), |r, col, ui| {
            let Some((what, value)) = rows.get(r) else { return };
            drop(if col == 0 { ui.label(what) } else { ui.label(widgets::strong(ui, value)) });
        });
    });
}

fn share_dialog(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let Some(e) = &mut st.editing else { return };
    let volumes: Vec<(String, String)> = online(here).into_iter().map(|v| (v.clone(), v.split(':').next().unwrap_or(&v).to_string())).collect();
    let title = e.was.as_ref().map_or_else(|| t!("pc-file-service-add-title"), |s| t!("pc-file-service-change-title", name = &s.name));
    let mut open = true;
    let mut close = false;
    widgets::dialog(&title, &mut open).default_width(440.).show(ctx, |ui| {
        share_form(ui, e, &volumes);
        ui.add_space(8.);
        let button = if e.was.is_some() { t!("pc-file-service-change-button") } else { t!("pc-file-service-add-button") };
        match widgets::dialog_buttons(ui, &button, e.complete(), false) {
            Some(true) => {
                match &e.was {
                    Some(s) => here.change(t!("pc-file-service-changed", name = &s.name), "pcfs.share.change", e.json()),
                    None => here.change(t!("pc-file-service-added", name = place(&e.volume, e.pathname.trim())), "pcfs.share.add", e.json()),
                }
                st.stale = true;
                close = true;
            }
            Some(false) => close = true,
            None => {}
        }
    });
    if close || !open {
        st.editing = None;
    }
}

fn share_form(ui: &mut egui::Ui, e: &mut Edit, volumes: &[(String, String)]) {
    const WIDE: f32 = 260.;
    widgets::form(ui, "pc-file-service-share", |ui| {
        match &e.was {
            Some(s) => drop(widgets::row(ui, &t!("pc-file-service-col-directory"), |ui| ui.label(place(&s.volume, &s.pathname)))),
            None => {
                widgets::row(ui, &t!("pc-file-service-row-volume"), |ui| frame::choice(ui, "pc-file-service-volume", WIDE, &mut e.volume, volumes));
                widgets::row(ui, &t!("pc-file-service-row-pathname"), |ui| ui.add(widgets::text_edit(&mut e.pathname).hint_text(t!("pc-file-service-pathname-hint")).desired_width(WIDE)));
                widgets::row(ui, &t!("pc-file-service-row-share-name"), |ui| ui.add(widgets::text_edit(&mut e.name).hint_text(t!("pc-file-service-share-name-hint")).desired_width(WIDE)));
            }
        }
        widgets::row(ui, &t!("pc-file-service-row-rights"), |ui| frame::setting(ui, "pc-file-service-rights", WIDE, &mut e.rights, RIGHTS, rights_label));
        let had = e.was.as_ref().is_some_and(|s| s.password);
        let choices = [(Password::None, t!("pc-file-service-password-none")), (Password::Keep, t!("pc-file-service-password-keep")), (Password::Set, t!("pc-file-service-password-set"))];
        let choices: Vec<_> = choices.into_iter().filter(|c| had || c.0 != Password::Keep).collect();
        widgets::row(ui, &t!("pc-file-service-row-password"), |ui| kit::segmented(ui, &choices, &mut e.password, true));
        if e.password == Password::Set {
            widgets::row(ui, "", |ui| ui.add(widgets::text_edit(&mut e.typed).password(true).char_limit(MAX_PASSWORD).desired_width(WIDE)));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_net_share_keeps_its_password_unless_another_or_none_is_chosen() {
        let share = NetShare { name: "TOM".into(), password: true, ..NetShare::default() };
        let mut e = Edit::of(&share);
        assert_eq!(e.json(), json!({"name": "TOM", "rights": "read"}));
        e.password = Password::None;
        assert_eq!(e.json(), json!({"name": "TOM", "rights": "read", "password": ""}));
        e.password = Password::Set;
        assert!(!e.complete(), "a password is asked for but not given");
        e.typed = "secret".into();
        assert!(e.complete());
        assert_eq!(e.json(), json!({"name": "TOM", "rights": "read", "password": "secret"}));
    }

    #[test]
    fn a_place_is_shown_without_domain_and_versions() {
        assert_eq!(place("Office:Drongo:Xerox", "Tom!1/Wow! Reports!12/March"), "Office: Tom/Wow! Reports/March");
    }

    #[test]
    fn settings_need_a_name_and_a_limit_the_service_takes() {
        let with = |name: &str, limit: &str| Settings { name: name.into(), limit: limit.into() }.complete();
        assert!(with("PCS", "15") && with("PCS", "1"));
        assert!(!with("", "15") && !with("PCS", "0") && !with("PCS", "many") && !with("SIXTEENCHARACTER", "15"));
    }
}
