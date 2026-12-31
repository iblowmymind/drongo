//! The File Service: volumes, the file drawers on each and their access
//! lists, who may do what on any of them, the File Manager and backups.

use super::super::entries::{self, Takes};
use super::super::grid::{Clicked, Col, Grid};
use super::super::kit::{self, Fetch, Here, Sort};
use super::super::{frame, style, widgets};
use super::{backup, browse, chs};
use crate::fleet::Allowed;
use crate::host::Instant;
use crate::model::{ChObject, Drawer, DrawerLine, Entries, Rights, Session, Volume, VolumeState};
use eframe::egui::{self, RichText};
use serde_json::json;
use std::time::Duration;

/// How many access list entries the Access tab shows at a time.
const PAGE: usize = 200;
const WRITE: u8 = 2;
/// The columns of the rights, by bit.
const RIGHTS: [u8; 5] = [1, WRITE, 8, 16, 4];

#[cfg(test)]
mod new_drawer_tests;

#[derive(Default)]
enum Dialog {
    #[default]
    None,
    NewVolume { name: String },
    /// A volume's description, state and Delete.
    Volume { was: String, description: String, state: VolumeState },
    Aliases { volume: String, alias: String },
    NewDrawer { name: String, owner: String, limit: u64 },
    Drawer(Edit),
    Access { drawer: String, member: String, rights: u8 },
}

/// A volume that is to be taken off-line, while the server is asked who is
/// connected to it.
struct Leaving {
    volume: String,
    to: VolumeState,
    sessions: Fetch<Vec<Session>>,
    since: Instant,
}

/// How long the answer may take: one that comes later, as when another page
/// was shown meanwhile, does nothing.
const LEAVING: Duration = Duration::from_secs(15);

/// A drawer's properties as edited, and as the server had them.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Edit {
    was: (String, String, u64),
    pages: u64,
    name: String,
    owner: String,
    limit: u64,
}

impl Edit {
    fn new(d: &DrawerLine) -> Edit {
        Edit { was: (d.name.clone(), d.owner.clone(), d.page_limit), pages: d.pages, name: d.name.clone(), owner: d.owner.clone(), limit: d.page_limit }
    }

    fn can_save(&self) -> bool {
        let (name, owner, limit) = &self.was;
        let changed = (self.name.trim(), self.owner.trim(), self.limit) != (name, owner, *limit);
        changed && !self.name.trim().is_empty() && !self.owner.trim().is_empty()
    }
}

/// A drawer's name edited in its own row, as a Finder or Explorer does:
/// Return or a click elsewhere keeps it, Escape puts the old one back.
struct Renaming {
    was: String,
    name: String,
    /// The field is yet to be focused, with all its text selected.
    fresh: bool,
}

impl Renaming {
    fn new(was: &str) -> Renaming {
        Renaming { was: was.to_string(), name: was.to_string(), fresh: true }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Volumes,
    Access,
    Browse,
    Backup,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Which {
    #[default]
    All,
    Offline,
}

/// What the Access tab looks for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Wanted {
    member: String,
    /// A right every entry shown has; 0 is any.
    right: u8,
    everyone: bool,
    volume: String,
    offset: usize,
}

#[derive(Default)]
struct AccessTab {
    wanted: Wanted,
    asked: Option<Wanted>,
    found: Fetch<Entries>,
}

#[derive(Default)]
pub struct State {
    tab: Tab,
    filter: String,
    which: Which,
    volume: Option<String>,
    drawer: Option<String>,
    drawer_filter: String,
    sort: Sort,
    drawers: Fetch<Vec<DrawerLine>>,
    detail: Fetch<Drawer>,
    /// The volume `drawers` is of, and that and the drawer `detail` is of.
    drawers_of: Option<String>,
    detail_of: Option<(String, String)>,
    /// The member chosen on the chosen drawer's access list.
    member: Option<String>,
    /// The drawer whose menu is open.
    menu: Option<String>,
    /// The drawer whose name is being edited in its row.
    renaming: Option<Renaming>,
    access: AccessTab,
    /// The Clearinghouse entry of the volume whose aliases are shown.
    entry: Fetch<ChObject>,
    leaving: Option<Leaving>,
    dialog: Dialog,
    /// Read again once the changes asked for are made.
    reread: bool,
    browse: browse::State,
    backup: backup::State,
}

/// A name without its domain and organization.
fn short(name: &str) -> &str {
    name.split(':').next().unwrap_or(name)
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    super::services::title(ui, here, "FS", &t!("page-names-files"), |ui, here| {
        if here.button(ui, "fs.volume.create", &t!("file-service-add-volume")) {
            st.dialog = Dialog::NewVolume { name: String::new() };
        }
    });
    let Some(volumes) = here.snap.volumes.clone() else {
        frame::padded(ui, |ui| kit::unavailable(ui, here.allowed("fs.volumes")));
        return;
    };
    let offline = volumes.iter().filter(|v| v.state != VolumeState::Online).count();
    here.status.push(t!("file-service-status", count = volumes.len(), offline = offline));
    if st.reread && here.settled() {
        st.reread = false;
        st.drawers.expire();
        st.detail.expire();
        st.access.found.expire();
        st.entry.expire();
    }
    leave_online(here, st);
    let tabs = [
        frame::Tab::new(Tab::Volumes, t!("file-service-tab-volumes")),
        frame::Tab::new(Tab::Access, t!("file-service-tab-access")),
        frame::Tab::new(Tab::Browse, t!("file-service-tab-browse")),
        frame::Tab::new(Tab::Backup, t!("file-service-tab-backup")),
    ];
    frame::tabs(ui, &tabs, &mut st.tab);
    match st.tab {
        Tab::Volumes => volumes_tab(ui, here, st, &volumes),
        Tab::Access => access_tab(ui, here, st, &volumes),
        Tab::Browse => browse::show(ui, here, &mut st.browse, &volumes),
        Tab::Backup => backup::show(ui, here, &mut st.backup, &volumes),
    }
    dialogs(ui.ctx(), here, st);
}

fn volumes_tab(ui: &mut egui::Ui, here: &mut Here, st: &mut State, volumes: &[Volume]) {
    if st.volume.as_ref().is_none_or(|v| !volumes.iter().any(|x| x.name == *v)) {
        st.volume = volumes.first().map(|v| v.name.clone());
    }
    frame::pane(ui, frame::At::Left, "fs-volumes", 340., |ui| volume_list(ui, here, st, volumes));
    let Some(v) = volumes.iter().find(|v| Some(&v.name) == st.volume.as_ref()) else { return };
    if st.drawers_of.as_ref() != Some(&v.name) {
        st.drawers = Fetch::default();
        st.drawers_of = Some(v.name.clone());
        st.drawer = None;
        st.menu = None;
        st.renaming = None;
    }
    st.drawers.keep_fresh(here.conn, "fs.drawers", json!({"volume": v.name}), Duration::from_secs(15));
    // One the server refused to make, or that is gone, is not shown.
    let there = |all: &Vec<DrawerLine>| all.iter().any(|d| Some(&d.name) == st.drawer.as_ref());
    if !st.reread && st.drawers.at.is_some() && !st.drawers.ok().is_none_or(there) {
        st.drawer = None;
    }
    frame::bar(ui, |ui| {
        ui.label(widgets::strong(ui, short(&v.name)));
        if let Some(d) = description(v) {
            ui.add(egui::Label::new(d).truncate());
        }
        frame::right(ui, |ui| {
            if ui.button(t!("file-service-properties")).clicked() {
                st.dialog = properties(v);
            }
            if here.button(ui, "fs.drawer.add", &t!("file-service-add-drawer")) {
                st.dialog = Dialog::NewDrawer { name: String::new(), owner: String::new(), limit: 0 };
            }
            kit::filter(ui, &mut st.drawer_filter, &t!("file-service-filter-drawers"), 150.);
            ui.label(t!("file-service-drawer-count", count = v.drawers));
        });
    });
    let chosen = st.drawer.clone();
    if let Some(name) = &chosen {
        frame::pane(ui, frame::At::Bottom, "fs-drawer", 260., |ui| drawer_pane(ui, here, st, v, name));
    }
    let Some(all) = st.drawers.show(ui) else { return };
    let mut rows: Vec<&DrawerLine> = all.iter().filter(|d| kit::matches(&st.drawer_filter, &format!("{} {}", d.name, d.owner))).collect();
    st.sort.apply(&mut rows, |d, c| match c {
        0 => kit::text_key(&d.name),
        1 => kit::text_key(&d.owner),
        2 => kit::SortKey::Number(d.entries as f64),
        _ => kit::SortKey::Number(f64::from(d.everyone.0)),
    });
    let columns = [Col::rest(t!("file-service-col-drawer")), Col::rest(t!("file-service-col-owner")), Col::new(t!("file-service-col-entries"), 70.).right(), Col::new(t!("file-service-col-everyone"), 190.)];
    let selected = rows.iter().position(|d| Some(&d.name) == chosen.as_ref());
    if st.renaming.as_ref().is_some_and(|n| !rows.iter().any(|d| d.name == n.was)) {
        st.renaming = None;
    }
    // Whether the name being edited is to be kept, once editing ends.
    let mut ended = None;
    let renaming = &mut st.renaming;
    let clicked = Grid::new("fs-drawers", &columns).sort(&mut st.sort).selected(selected).menus().show(ui, rows.len(), |r, c, ui| {
        let Some(d) = rows.get(r) else { return };
        match c {
            0 => match renaming.as_mut().filter(|n| n.was == d.name) {
                Some(n) => ended = ended.or(rename_field(ui, n)),
                None => drop(ui.label(widgets::strong(ui, &d.name))),
            },
            1 => drop(ui.label(&d.owner)),
            2 => drop(ui.label(d.entries.to_string())),
            _ => everyone(ui, d.everyone),
        }
    });
    let mut renamed = None;
    if let Some(keep) = ended {
        if let Some(n) = st.renaming.take() {
            let to = n.name.trim();
            if keep && !to.is_empty() && to != n.was {
                here.change(t!("file-service-renamed-drawer", name = n.was.as_str(), to = to), "fs.drawer.set", json!({"volume": v.name, "drawer": n.was, "name": to}));
                // It is shown under its new name once the server has it.
                st.drawer = Some(to.to_string());
                st.detail_of = None;
                st.reread = true;
                renamed = Some((n.was.clone(), to.to_string()));
            }
        }
    }
    if let Some(d) = clicked.row.and_then(|r| rows.get(r)) {
        let name = match &renamed {
            Some((was, to)) if *was == d.name => to.clone(),
            _ => d.name.clone(),
        };
        st.drawer = Some(name.clone());
        st.member = None;
        if clicked.menu {
            st.menu = Some(name);
        }
        // A double click in the name being edited selects a word of it.
        if clicked.double && st.renaming.is_none() && here.may("fs.browse") {
            st.browse.open(&v.name, &d.name);
            st.tab = Tab::Browse;
        }
    }
    // The menu opens where the row was clicked with the other button, and
    // stays there until something in it or outside it is clicked.
    let id = |name: &str| ui.scope_id().with(("fs-drawer-menu", name));
    let line = st.menu.as_ref().and_then(|m| rows.iter().find(|d| d.name == *m)).map(|d| (*d).clone());
    let Some(line) = line else {
        if let Some(old) = st.menu.take() {
            egui::Popup::close_id(ui.ctx(), id(&old));
        }
        return;
    };
    let shown = egui::Popup::new(id(&line.name), ui.ctx().clone(), egui::PopupAnchor::PointerFixed, ui.layer_id())
        .kind(egui::PopupKind::Menu)
        .layout(egui::Layout::top_down_justified(egui::Align::Min))
        .style(egui::containers::menu::menu_style)
        .open_memory(clicked.menu.then_some(egui::SetOpenCommand::Bool(true)))
        .show(|ui| drawer_menu(ui, here, st, v, &line));
    if shown.is_none() {
        st.menu = None;
    }
}

/// What can be done with a drawer, as the buttons under its access list
/// and its Properties dialog do.
fn drawer_menu(ui: &mut egui::Ui, here: &mut Here, st: &mut State, v: &Volume, d: &DrawerLine) {
    if menu_item(ui, here.allowed("fs.browse"), None, t!("file-service-open-in-manager")) {
        st.browse.open(&v.name, &d.name);
        st.tab = Tab::Browse;
    }
    if menu_item(ui, here.allowed("fs.drawer.set"), None, t!("file-service-menu-rename")) {
        st.renaming = Some(Renaming::new(&d.name));
    }
    if menu_item(ui, here.allowed("fs.drawer.delete"), None, t!("file-service-menu-delete")) {
        delete_drawer(here, &v.name, &d.name);
    }
    ui.separator();
    if ui.button(t!("file-service-properties")).clicked() {
        st.dialog = Dialog::Drawer(Edit::new(d));
    }
}

/// The field a drawer's name is edited in.  Once it is left this says
/// whether to keep the name: not when that was by Escape.
fn rename_field(ui: &mut egui::Ui, n: &mut Renaming) -> Option<bool> {
    let mut out = egui::TextEdit::singleline(&mut n.name)
        .id_salt(("fs-drawer-rename", &n.was))
        .margin(egui::Margin::symmetric(3, 1))
        .align(egui::Align2::LEFT_CENTER)
        .desired_width(f32::INFINITY)
        .show(ui);
    if n.fresh {
        n.fresh = false;
        out.response.request_focus();
        out.state.cursor.set_char_range(Some(egui::text::CCursorRange::select_all_str(&n.name)));
        out.state.store(ui.ctx(), out.response.id);
        return None;
    }
    out.response.lost_focus().then(|| !ui.input(|i| i.key_pressed(egui::Key::Escape)))
}

/// Ask before deleting a drawer and everything in it.
fn delete_drawer(here: &mut Here, volume: &str, name: &str) {
    here.confirm(
        &t!("file-service-delete-drawer-title"),
        t!("file-service-delete-drawer-text", name = name, volume = volume),
        &t!("file-service-delete-button"),
        true,
        t!("file-service-deleted-drawer", name = name),
        vec![("fs.drawer.delete", json!({"volume": volume, "name": name}))],
    );
}

/// What everyone may do: it stands out when that is to write.
fn everyone(ui: &mut egui::Ui, rights: Rights) {
    if rights.0 & WRITE != 0 {
        ui.label(widgets::strong(ui, rights.text()).color(style::error(ui.visuals())));
    } else if rights.0 != 0 {
        ui.label(rights.text());
    }
}

fn properties(v: &Volume) -> Dialog {
    Dialog::Volume { was: v.name.clone(), description: v.description.clone().unwrap_or_default(), state: v.state }
}

fn volume_list(ui: &mut egui::Ui, here: &mut Here, st: &mut State, volumes: &[Volume]) {
    frame::bar(ui, |ui| kit::filter(ui, &mut st.filter, &t!("file-service-filter-volumes"), f32::INFINITY));
    let offline = volumes.iter().filter(|v| v.state != VolumeState::Online).count();
    let tabs = [frame::Tab::new(Which::All, t!("file-service-volumes-all")).count(volumes.len()), frame::Tab::new(Which::Offline, t!("file-service-volumes-offline")).count(offline)];
    frame::tabs_over(ui, &tabs, &mut st.which, |_| {});
    let rows: Vec<&Volume> = volumes
        .iter()
        .filter(|v| st.which == Which::All || v.state != VolumeState::Online)
        .filter(|v| kit::matches(&st.filter, &format!("{} {}", v.name, v.description.as_deref().unwrap_or(""))))
        .collect();
    const ROW: f32 = 40.;
    egui::ScrollArea::vertical().id_salt("volumes").auto_shrink([false, false]).show_rows(ui, ROW, rows.len(), |ui, range| {
        for v in rows.get(range).unwrap_or_default() {
            let r = volume_row(ui, v, Some(&v.name) == st.volume.as_ref(), ROW);
            if r.clicked() || r.secondary_clicked() {
                st.volume = Some(v.name.clone());
            }
            r.context_menu(|ui| volume_menu(ui, here, st, v));
        }
    });
}

/// What can be done with a volume: its state, the present one marked, and
/// what the page has buttons for.
fn volume_menu(ui: &mut egui::Ui, here: &mut Here, st: &mut State, v: &Volume) {
    let allowed = here.allowed("fs.volume.state");
    for (state, text) in [(VolumeState::Online, t!("file-service-volume-online")), (VolumeState::Open, t!("file-service-menu-open")), (VolumeState::Closed, t!("file-service-menu-closed"))] {
        let r = ui.add_enabled(allowed == Allowed::Yes, egui::RadioButton::new(v.state == state, text));
        let r = match kit::why_not(allowed) {
            None => r,
            Some(why) => r.on_disabled_hover_text(why),
        };
        if r.clicked() && v.state != state {
            set_state(here, st, v, state);
        }
    }
    ui.separator();
    // A volume's aliases are of its Clearinghouse entry, which it has once
    // it was online.
    let unregistered = v.description.is_none().then(|| t!("file-service-aliases-unregistered"));
    if menu_item(ui, here.allowed("chs.object"), unregistered, t!("file-service-aliases")) {
        st.entry = Fetch::default();
        st.dialog = Dialog::Aliases { volume: v.name.clone(), alias: String::new() };
    }
    if menu_item(ui, here.allowed("fs.drawer.add"), None, t!("file-service-add-drawer")) {
        st.dialog = Dialog::NewDrawer { name: String::new(), owner: String::new(), limit: 0 };
    }
    let online = (v.state == VolumeState::Online).then(|| t!("file-service-delete-volume-online"));
    if menu_item(ui, here.allowed("fs.volume.delete"), online, t!("file-service-delete-volume")) {
        delete_volume(here, v);
    }
    ui.separator();
    if ui.button(t!("file-service-properties")).clicked() {
        st.dialog = properties(v);
    }
}

/// A row of the menu for a method: off, saying why, when the person may not
/// call it or `unless` says something.
fn menu_item(ui: &mut egui::Ui, allowed: Allowed, unless: Option<String>, text: String) -> bool {
    let why = kit::why_not(allowed).or(unless);
    let r = ui.add_enabled(why.is_none(), egui::Button::new(text));
    match why {
        None => r.clicked(),
        Some(why) => {
            r.on_disabled_hover_text(why);
            false
        }
    }
}

/// Bring a volume to a state.  One that leaves online is asked about first
/// when somebody is connected to it, as the Executive's Offline Volume does.
fn set_state(here: &mut Here, st: &mut State, v: &Volume, to: VolumeState) {
    if v.state == VolumeState::Online && to != VolumeState::Online {
        st.leaving = Some(Leaving { volume: v.name.clone(), to, sessions: Fetch::default(), since: Instant::now() });
    } else {
        let (done, params) = state_change(&v.name, to);
        here.change(done, "fs.volume.state", params);
    }
}

fn state_change(volume: &str, to: VolumeState) -> (String, serde_json::Value) {
    (t!("file-service-set-volume-state", name = volume, state = to.text()), json!({"name": volume, "state": to.api()}))
}

/// Take the volume `leaving` off-line once the server said who is connected
/// to it: at once if nobody is, else when the person agrees.
fn leave_online(here: &mut Here, st: &mut State) {
    let Some(l) = &mut st.leaving else { return };
    if l.since.elapsed() > LEAVING {
        st.leaving = None;
        return;
    }
    let known = here.may("server.sessions");
    if known && !l.sessions.poll(here.conn) {
        if !l.sessions.loading() {
            l.sessions.request(here.conn, "server.sessions", json!({}));
        }
        return;
    }
    let (done, params) = state_change(&l.volume, l.to);
    let text = match l.sessions.ok().map(|all| connected(all, &l.volume)) {
        Some(users) if users.is_empty() => None,
        Some(users) => Some(t!("file-service-disconnect-text", name = short(&l.volume), users = listed(&users))),
        None => Some(t!("file-service-disconnect-unknown", name = short(&l.volume))),
    };
    st.leaving = None;
    match text {
        None => here.change(done, "fs.volume.state", params),
        Some(text) => here.confirm(&t!("file-service-disconnect-title"), text, &t!("file-service-disconnect-button"), true, done, vec![("fs.volume.state", params)]),
    }
}

/// Who has a File Service session on a volume, each once.
fn connected(sessions: &[Session], volume: &str) -> Vec<String> {
    let on = |s: &&Session| s.service == "File Service" && s.peer.as_deref().is_some_and(|p| p.eq_ignore_ascii_case(volume));
    let mut users: Vec<String> = sessions.iter().filter(on).map(|s| s.user.clone().unwrap_or_default()).collect();
    users.sort();
    users.dedup();
    users
}

/// The first few names, and how many more there are.
fn listed(users: &[String]) -> String {
    const SHOWN: usize = 6;
    let mut names: Vec<String> = users.iter().take(SHOWN).map(|u| short(u).to_string()).collect();
    if users.len() > SHOWN {
        names.push(t!("file-service-more-users", count = users.len() - SHOWN));
    }
    names.join(&t!("shared-list-separator"))
}

fn delete_volume(here: &mut Here, v: &Volume) {
    here.confirm(
        &t!("file-service-delete-volume-title"),
        t!("file-service-delete-volume-text", name = v.name, count = v.drawers),
        &t!("file-service-delete-button"),
        true,
        t!("file-service-deleted-volume", name = v.name),
        vec![("fs.volume.delete", json!({"name": v.name, "force": true}))],
    );
}

/// What a volume's description adds to its name.
fn description(v: &Volume) -> Option<&str> {
    v.description.as_deref().filter(|d| !d.is_empty() && *d != short(&v.name))
}

/// A volume: its name over its description, how many drawers it has or
/// that it is not online.
fn volume_row(ui: &mut egui::Ui, v: &Volume, selected: bool, height: f32) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), egui::Sense::click());
    if !ui.is_rect_visible(rect) {
        return r;
    }
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListItem, true, selected, &v.name));
    let vis = ui.visuals().clone();
    let fill = if selected {
        vis.selection.bg_fill
    } else if r.hovered() {
        vis.selection.bg_fill.gamma_multiply(0.35)
    } else {
        egui::Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, 0., fill);
    ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, style::hairline(&vis));
    let body = egui::TextStyle::Body.resolve(ui.style());
    let (text, font, color) = match v.state {
        VolumeState::Online => (kit::count(v.drawers as f64), body.clone(), style::secondary(&vis)),
        VolumeState::Open | VolumeState::Closed => (v.state.text(), style::strong_font(ui), style::error(&vis)),
    };
    let at_right = ui.painter().text(egui::pos2(rect.right() - 10., rect.top() + 13.), egui::Align2::RIGHT_CENTER, text, font, color);
    let line = |text: RichText, y: f32, room: f32, color: egui::Color32| {
        let galley = egui::WidgetText::from(text).into_galley(ui, Some(egui::TextWrapMode::Truncate), room.max(20.), egui::TextStyle::Body);
        ui.painter().galley(egui::pos2(rect.left() + frame::EDGE, rect.top() + y - galley.size().y / 2.), galley, color);
    };
    line(widgets::strong(ui, short(&v.name)), 13., at_right.left() - rect.left() - frame::EDGE - 8., vis.strong_text_color());
    line(RichText::new(description(v).unwrap_or("")).small(), 29., rect.width() - 2. * frame::EDGE, style::secondary(&vis));
    r
}

fn rights_columns() -> impl Iterator<Item = Col> {
    RIGHTS.into_iter().map(|bit| Col::new(Rights::label(bit), 62.).middle())
}

/// The chosen drawer's access list, a tick for each right; a click on
/// one gives or takes it.
fn drawer_pane(ui: &mut egui::Ui, here: &mut Here, st: &mut State, v: &Volume, name: &str) {
    let key = (v.name.clone(), name.to_string());
    if st.detail_of.as_ref() != Some(&key) {
        st.detail = Fetch::default();
        st.detail_of = Some(key);
    }
    st.detail.keep_fresh(here.conn, "fs.drawer", json!({"volume": v.name, "drawer": name}), Duration::from_secs(10));
    let line = st.drawers.ok().and_then(|all| all.iter().find(|d| d.name == name)).cloned();
    let detail = st.detail.ok().cloned();
    let member = st.member.clone().filter(|m| detail.as_ref().is_some_and(|d| d.access.iter().any(|a| a.member == *m)));
    frame::band(ui, name, |ui| {
        // Right to left.
        frame::right(ui, |ui| {
            if let Some(d) = &line {
                if ui.button(t!("file-service-properties")).clicked() {
                    st.dialog = Dialog::Drawer(Edit::new(d));
                }
            }
            if here.button(ui, "fs.browse", &t!("file-service-open-in-manager")) {
                st.browse.open(&v.name, name);
                st.tab = Tab::Browse;
            }
            ui.add_enabled_ui(member.is_some(), |ui| {
                if here.button(ui, "fs.drawer.access.set", &t!("file-service-remove-entry")) {
                    if let Some(m) = &member {
                        set_access(here, st, &v.name, name, m, Rights(0));
                    }
                }
            });
            if here.button(ui, "fs.drawer.access.set", &t!("file-service-add-entry")) {
                st.dialog = Dialog::Access { drawer: name.to_string(), member: String::new(), rights: 1 };
            }
        });
    });
    let Some(d) = st.detail.show(ui).cloned() else { return };
    let mut columns = vec![Col::rest(t!("file-service-col-name")), Col::new(t!("file-service-col-domain"), 140.), Col::new(t!("file-service-col-organization"), 140.)];
    columns.extend(rights_columns());
    let selected = d.access.iter().position(|a| Some(&a.member) == member.as_ref());
    let clicked = Grid::new("fs-access", &columns).selected(selected).show(ui, d.access.len(), |r, c, ui| {
        if let Some(a) = d.access.get(r) {
            access_cell(ui, &a.member, a.rights, c);
        }
    });
    let Some(a) = clicked.row.and_then(|r| d.access.get(r)) else { return };
    st.member = Some(a.member.clone());
    if let Some(bit) = right_clicked(clicked, 3).filter(|_| here.allowed("fs.drawer.access.set") == Allowed::Yes) {
        set_access(here, st, &v.name, name, &a.member, Rights(a.rights.0 ^ bit));
    }
}

/// The right whose column was clicked, the first of them at `first`.
fn right_clicked(c: Clicked, first: usize) -> Option<u8> {
    RIGHTS.get(c.column.checked_sub(first)?).copied()
}

fn set_access(here: &mut Here, st: &mut State, volume: &str, drawer: &str, member: &str, rights: Rights) {
    let done = if rights.0 == 0 { t!("file-service-access-removed", member = member, drawer = drawer) } else { t!("file-service-gave-access", member = member, rights = rights.text(), drawer = drawer) };
    here.change(done, "fs.drawer.access.set", json!({"volume": volume, "drawer": drawer, "member": member, "rights": rights.list()}));
    st.reread = true;
}

/// A cell of an access list: the name's three parts, then its rights.
fn access_cell(ui: &mut egui::Ui, member: &str, rights: Rights, column: usize) {
    let all = member == "*:*:*";
    let color = if all { style::error(ui.visuals()) } else { ui.visuals().text_color() };
    match column {
        0 => drop(ui.label(widgets::strong(ui, short(member)).color(if all { color } else { ui.visuals().strong_text_color() }))),
        1 | 2 => drop(ui.label(RichText::new(member.split(':').nth(column).unwrap_or("")).color(color))),
        c => {
            if RIGHTS.get(c - 3).is_some_and(|bit| rights.0 & bit != 0) {
                tick(ui, color);
            }
        }
    }
}

fn tick(ui: &mut egui::Ui, color: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(10., 10.), egui::Sense::hover());
    let at = |x: f32, y: f32| rect.min + egui::vec2(x, y);
    ui.painter().add(egui::Shape::line(vec![at(1., 5.5), at(4., 8.5), at(9., 1.5)], egui::Stroke::new(1.6, color)));
}

fn access_tab(ui: &mut egui::Ui, here: &mut Here, st: &mut State, volumes: &[Volume]) {
    let t = &mut st.access;
    let mut page = false;
    let total = t.found.ok().map_or(0, |f| f.total);
    let shown = t.found.ok().map_or(0, |f| f.entries.len());
    frame::bar(ui, |ui| {
        let before = (t.wanted.member.clone(), t.wanted.right, t.wanted.everyone, t.wanted.volume.clone());
        ui.add_enabled_ui(!t.wanted.everyone, |ui| kit::filter(ui, &mut t.wanted.member, &t!("file-service-access-who"), 240.));
        ui.checkbox(&mut t.wanted.everyone, t!("file-service-access-everyone"));
        frame::separator(ui);
        let mut rights = vec![(0, t!("file-service-access-any-right"))];
        rights.extend(RIGHTS.map(|bit| (bit, Rights::label(bit))));
        frame::choice(ui, "fs-access-right", 100., &mut t.wanted.right, &rights);
        let mut on = vec![(String::new(), t!("file-service-access-all-volumes"))];
        on.extend(volumes.iter().map(|v| (v.name.clone(), short(&v.name).to_string())));
        frame::choice(ui, "fs-access-volume", 150., &mut t.wanted.volume, &on);
        if before != (t.wanted.member.clone(), t.wanted.right, t.wanted.everyone, t.wanted.volume.clone()) {
            t.wanted.offset = 0;
        }
        frame::right(ui, |ui| page = frame::pager(ui, &mut t.wanted.offset, shown, total, PAGE));
    });
    if t.asked.as_ref() != Some(&t.wanted) || page {
        t.asked = Some(t.wanted.clone());
        t.found.expire();
    }
    let mut params = json!({"member": t.wanted.member.trim(), "everyone": t.wanted.everyone, "volume": t.wanted.volume, "offset": t.wanted.offset, "limit": PAGE});
    if let Some(p) = params.as_object_mut().filter(|_| t.wanted.right != 0) {
        p.insert("rights".into(), json!(t.wanted.right));
    }
    t.found.keep_fresh(here.conn, "fs.access", params, Duration::from_secs(30));
    let Some(found) = t.found.show(ui) else { return };
    let mut columns = vec![Col::rest(t!("file-service-col-drawer")), Col::new(t!("file-service-col-volume"), 140.), Col::rest(t!("file-service-col-name")), Col::new(t!("file-service-col-domain"), 120.), Col::new(t!("file-service-col-organization"), 120.)];
    columns.extend(rights_columns());
    let clicked = Grid::new("fs-all-access", &columns).show(ui, found.entries.len(), |r, c, ui| {
        let Some(e) = found.entries.get(r) else { return };
        match c {
            0 => drop(ui.label(widgets::strong(ui, &e.drawer))),
            1 => drop(ui.label(short(&e.volume))),
            c => access_cell(ui, &e.member, e.rights, c - 2),
        }
    });
    if let Some(e) = clicked.row.and_then(|r| found.entries.get(r)).cloned() {
        if clicked.double {
            st.tab = Tab::Volumes;
            st.drawers_of = Some(e.volume.clone());
            st.drawers = Fetch::default();
            st.volume = Some(e.volume);
            st.drawer = Some(e.drawer);
            st.member = Some(e.member);
        }
    }
}

fn dialogs(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let volume = st.volume.clone().unwrap_or_default();
    let mut open = true;
    let mut close = false;
    let mut rename = None;
    let mut to = None;
    match &mut st.dialog {
        Dialog::None => return,
        Dialog::NewVolume { name } => {
            widgets::dialog(&t!("file-service-add-volume-title"), &mut open).show(ctx, |ui| {
                widgets::form(ui, "vol", |ui| widgets::row(ui, &t!("file-service-row-name"), |ui| ui.add(widgets::text_edit(name).desired_width(240.))));
                match widgets::dialog_buttons(ui, &t!("file-service-add-button"), !name.trim().is_empty(), false) {
                    Some(true) => {
                        here.change(t!("file-service-created-volume", name = name.trim()), "fs.volume.create", json!({"name": name.trim()}));
                        close = true;
                    }
                    Some(false) => close = true,
                    None => {}
                }
            });
        }
        Dialog::Volume { was, description, state } => {
            let Some(v) = here.snap.volumes.as_ref().and_then(|all| all.iter().find(|v| v.name == *was)).cloned() else {
                st.dialog = Dialog::None;
                return;
            };
            widgets::dialog(&v.name, &mut open).default_width(440.).show(ctx, |ui| {
                widgets::form(ui, "volume", |ui| {
                    widgets::row(ui, &t!("file-service-row-description"), |ui| ui.add_enabled(here.may("chs.description.set"), widgets::text_edit(description).desired_width(280.)));
                    widgets::row(ui, &t!("file-service-row-state"), |ui| kit::segmented(ui, &VolumeState::ALL.map(|s| (s, s.text())), state, here.may("fs.volume.state")));
                });
                ui.add_space(style::GAP);
                ui.horizontal(|ui| {
                    // Only what is not online can be deleted.
                    let online = v.state == VolumeState::Online;
                    let r = ui.add_enabled_ui(!online, |ui| here.button(ui, "fs.volume.delete", &t!("file-service-delete-volume")));
                    if r.inner {
                        delete_volume(here, &v);
                        close = true;
                    }
                    if online {
                        r.response.on_hover_text(t!("file-service-delete-volume-online"));
                    }
                });
                let was_described = v.description.clone().unwrap_or_default();
                let described = description.trim() != was_described;
                match widgets::dialog_buttons(ui, &t!("file-service-save-button"), described || *state != v.state, false) {
                    Some(true) => {
                        if described {
                            here.change(t!("file-service-described-volume", name = v.name), "chs.description.set", json!({"name": v.name, "description": description.trim()}));
                        }
                        if *state != v.state {
                            to = Some((v.clone(), *state));
                        }
                        close = true;
                    }
                    Some(false) => close = true,
                    None => {}
                }
            });
        }
        Dialog::Aliases { volume, alias } => {
            st.entry.keep_fresh(here.conn, "chs.object", json!({"name": volume}), Duration::from_secs(15));
            st.reread |= chs::aliases_dialog(ctx, here, &mut open, volume, &st.entry, alias);
        }
        Dialog::NewDrawer { name, owner, limit } => {
            widgets::dialog(&t!("file-service-add-drawer-title"), &mut open).show(ctx, |ui| {
                widgets::form(ui, "drawer", |ui| {
                    widgets::row(ui, &t!("file-service-col-volume"), |ui| ui.label(&volume));
                    drawer_fields(ui, here, name, owner, limit);
                });
                match widgets::dialog_buttons(ui, &t!("file-service-add-button"), !name.trim().is_empty() && !owner.trim().is_empty(), false) {
                    Some(true) => {
                        here.change(t!("file-service-added-drawer", name = name.trim()), "fs.drawer.add", json!({"volume": volume, "name": name.trim(), "owner": owner.trim(), "pageLimit": limit}));
                        rename = Some(name.trim().to_string());
                        close = true;
                    }
                    Some(false) => close = true,
                    None => {}
                }
            });
        }
        Dialog::Drawer(e) => {
            let was = e.was.0.clone();
            widgets::dialog(&was, &mut open).default_width(440.).show(ctx, |ui| {
                ui.add_enabled_ui(here.may("fs.drawer.set"), |ui| {
                    widgets::form(ui, "drawer-edit", |ui| {
                        drawer_fields(ui, here, &mut e.name, &mut e.owner, &mut e.limit);
                        // A page is 512 bytes.
                        widgets::row(ui, &t!("file-service-row-pages"), |ui| ui.label(t!("file-service-pages-used", pages = kit::count(e.pages as f64), size = kit::bytes((e.pages * 512) as f64))));
                    });
                });
                ui.add_space(style::GAP);
                if here.button(ui, "fs.drawer.delete", &t!("file-service-delete-drawer")) {
                    delete_drawer(here, &volume, &was);
                    close = true;
                }
                match widgets::dialog_buttons(ui, &t!("file-service-save-button"), e.can_save() && here.may("fs.drawer.set"), false) {
                    Some(true) => {
                        let name = e.name.trim();
                        here.change(t!("file-service-changed-drawer", drawer = was), "fs.drawer.set", json!({"volume": volume, "drawer": was, "name": name, "owner": e.owner.trim(), "pageLimit": e.limit}));
                        rename = Some(name.to_string());
                        close = true;
                    }
                    Some(false) => close = true,
                    None => {}
                }
            });
        }
        Dialog::Access { drawer, member, rights } => {
            let mut give = None;
            widgets::dialog(&t!("file-service-add-entry-title"), &mut open).show(ctx, |ui| {
                widgets::form(ui, "access", |ui| {
                    widgets::row(ui, &t!("file-service-col-drawer"), |ui| ui.label(drawer.as_str()));
                    widgets::row(ui, &t!("file-service-row-member"), |ui| entries::field_with(ui, here, member, 280., Takes::Member, &t!("file-service-member-hint")));
                    widgets::row(ui, &t!("file-service-row-rights"), |ui| {
                        for bit in RIGHTS {
                            let mut on = *rights & bit != 0;
                            if ui.checkbox(&mut on, Rights::label(bit)).changed() {
                                *rights ^= bit;
                            }
                        }
                    });
                });
                match widgets::dialog_buttons(ui, &t!("file-service-add-button"), !member.trim().is_empty() && *rights != 0, false) {
                    Some(true) => {
                        give = Some((drawer.clone(), member.trim().to_string(), Rights(*rights)));
                        close = true;
                    }
                    Some(false) => close = true,
                    None => {}
                }
            });
            if let Some((drawer, member, rights)) = give {
                set_access(here, st, &volume, &drawer, &member, rights);
            }
        }
    }
    if let Some((v, state)) = to {
        set_state(here, st, &v, state);
    }
    if let Some(name) = rename {
        // It is shown under its new name once the server has it.
        st.drawer = Some(name);
        st.detail_of = None;
    }
    if close || !open {
        st.dialog = Dialog::None;
        st.reread = true;
    }
}

fn drawer_fields(ui: &mut egui::Ui, here: &mut Here, name: &mut String, owner: &mut String, limit: &mut u64) {
    widgets::row(ui, &t!("file-service-row-name"), |ui| ui.add(widgets::text_edit(name).desired_width(240.)));
    widgets::row(ui, &t!("file-service-col-owner"), |ui| entries::field(ui, here, owner, 240., Takes::Member));
    widgets::row(ui, &t!("file-service-row-page-limit"), |ui| {
        ui.add(egui::DragValue::new(limit).range(0..=u32::MAX).custom_formatter(|n, _| if n == 0. { t!("file-service-limit-none") } else { format!("{n:.0}") }));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(service: &str, user: &str, peer: &str) -> Session {
        serde_json::from_value(json!({"service": service, "protocol": "Filing", "user": user, "peer": peer, "since": 0})).unwrap()
    }

    #[test]
    fn those_connected_to_a_volume_are_named_once_and_others_not_at_all() {
        let all = [
            session("File Service", "Bob Bell:D:O", "Cyan:D:O"),
            session("File Service", "Ann Ames:D:O", "cyan:d:o"),
            session("File Service", "Bob Bell:D:O", "Cyan:D:O"),
            session("File Service", "Cy Cole:D:O", "Teal:D:O"),
            session("Executive", "Di Dunn:D:O", "Cyan:D:O"),
        ];
        let users = connected(&all, "Cyan:D:O");
        assert_eq!(users, ["Ann Ames:D:O", "Bob Bell:D:O"]);
        assert_eq!(listed(&users), "Ann Ames, Bob Bell");
        assert!(connected(&all, "Pink:D:O").is_empty());
        let many: Vec<String> = (1..=8).map(|n| format!("U{n}:D:O")).collect();
        assert_eq!(listed(&many), "U1, U2, U3, U4, U5, U6, 2 more");
    }
}
