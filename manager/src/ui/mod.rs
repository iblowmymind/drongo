//! The manager's window: a menu bar and toolbar, the inventory of
//! servers down the left, the chosen page in the middle and a status bar
//! at the foot.  Pages live in `pages`; what they share in `kit`.

pub mod adapters;
pub mod addresses;
pub mod autoprint;
pub mod entries;
pub mod fixed;
pub mod frame;
pub mod grid;
pub mod icons;
pub mod kit;
pub mod menu;
pub mod network_number;
pub mod pages;
pub mod paint;
pub mod picture;
pub mod style;
pub mod theme;
pub mod viewer;
pub mod widgets;

use crate::alarms::{self, Severity};
use crate::client::Endpoint;
use crate::host::Instant;
use crate::fleet::{self, Connection, Link, Waker};
use crate::saved::{self, SavedServer, Settings};
use eframe::egui::{self, RichText};
use kit::{Confirm, Here, Pending, Toast, ToastKind};
use pages::Page;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// Narrower than this, a window is a phone's.
const NARROW: f32 = 700.;

/// Whether pages are laid out for a phone.
pub fn narrow(ctx: &egui::Context) -> bool {
    ctx.content_rect().width() < NARROW
}

/// How the window starts.
#[derive(Default)]
pub struct Launch {
    /// A server to add for this run: what to call it, and where it is.
    pub connect: Option<(String, Endpoint)>,
    /// What keeps saved servers and preferences (`host::settings_path` for
    /// the manager's own window); None keeps nothing between runs.
    pub settings: Option<PathBuf>,
}

/// The window's Wayland app id and X11 class.  Linux desktops find the
/// window's name and icon by it, in packaging/drongo-manager.desktop.
#[cfg(not(target_family = "wasm"))]
const APP_ID: &str = "drongo-manager";

/// The manager's logo.
const ICON: &[u8] = include_bytes!("icon-256.png");

/// The manager's own window.
#[cfg(not(target_family = "wasm"))]
fn viewport() -> egui::ViewportBuilder {
    let viewport = egui::ViewportBuilder::default().with_app_id(APP_ID).with_title(t!("window-title")).with_inner_size([1280.0, 800.0]).with_min_inner_size([900.0, 560.0]);
    #[cfg(target_os = "macos")]
    let icon = egui::IconData::default();
    #[cfg(not(target_os = "macos"))]
    let icon = eframe::icon_data::from_png_bytes(ICON).unwrap_or_default();
    viewport.with_icon(icon)
}

/// Open the manager's window; returns when it is closed.
#[cfg(not(target_family = "wasm"))]
pub fn run(launch: Launch) -> Result<(), String> {
    let options = eframe::NativeOptions { viewport: viewport(), ..Default::default() };
    eframe::run_native(&t!("window-title"), options, Box::new(move |cc| Ok(Box::new(App::new(&cc.egui_ctx, launch))))).map_err(|e| t!("window-no-window", error = e.to_string()))
}

/// What the middle of the window shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Dashboard,
    Alarms,
    Activity,
    Console,
    Settings,
    Server(usize, Page),
}

impl View {
    /// The page of a browser's address, by its `slug`.
    fn kept(slug: &str) -> View {
        let all = [View::Alarms, View::Activity, View::Console, View::Settings];
        all.into_iter().chain(Page::ALL.map(|p| View::Server(0, p))).find(|v| v.slug() == slug).unwrap_or(View::Dashboard)
    }

    /// Its name in the address: only the page's own server is there again.
    fn slug(self) -> String {
        match self {
            View::Dashboard | View::Server(1.., _) => String::new(),
            View::Alarms | View::Activity | View::Console | View::Settings => format!("{self:?}").to_lowercase(),
            View::Server(0, page) => format!("server-{page:?}").to_lowercase(),
        }
    }
}

/// One managed server: its connection and its pages' state.
pub struct Managed {
    pub conn: Connection,
    pub pages: pages::ServerPages,
    /// What its pages' fields for a Clearinghouse name offer.
    finder: entries::Finder,
    /// Its name in the Clearinghouse as last seen (`SavedServer::name`),
    /// for while it does not answer.
    known: String,
    /// Its printers' documents, printed here as their default action says.
    pub autoprint: autoprint::AutoPrint,
}

impl Managed {
    /// Its name in the Clearinghouse ("Kestrel:PARC:Xerox"), or what the
    /// manager calls it until that is known.
    pub fn name(&self) -> String {
        self.conn.name().or_else(|| Some(self.known.clone()).filter(|n| !n.is_empty())).unwrap_or_else(|| self.conn.label.clone())
    }

    /// Its name, domain and organization; the last two are empty until
    /// its name is known.
    pub fn place(&self) -> (String, String, String) {
        let name = self.name();
        let mut parts = name.splitn(3, ':').map(str::to_string);
        match (parts.next(), parts.next(), parts.next()) {
            (Some(n), Some(d), Some(o)) if self.conn.name().is_some() || !self.known.is_empty() => (n, d, o),
            _ => (name, String::new(), String::new()),
        }
    }
}

/// What was asked for in the sidebar.
enum Go {
    View(View),
    Edit(usize),
    Remove(usize),
}

/// The Add Server dialog.
#[derive(Default)]
struct AddServer {
    label: String,
    address: String,
    error: Option<String>,
    /// Editing the server at this index rather than adding one.
    editing: Option<usize>,
}

/// The search field at the top.
#[derive(Default)]
struct SearchBox {
    text: String,
    /// The result Enter goes to.
    chosen: usize,
    /// Its results are shown.
    open: bool,
}

pub struct App {
    settings: Settings,
    path: Option<PathBuf>,
    servers: Vec<Managed>,
    alarms: alarms::Book,
    view: View,
    pending: Vec<Pending>,
    toasts: Vec<Toast>,
    confirm: Option<Confirm>,
    add: Option<AddServer>,
    search: SearchBox,
    global: pages::Global,
    wake: Waker,
    /// The last time alarms were worked out.
    judged: Option<Instant>,
    /// The About window is open.
    about: bool,
    /// The logo in it, once it was open.
    logo: Option<egui::TextureHandle>,
    /// The sidebar's filter, and what was opened or closed in it.
    filter: String,
    opened: BTreeMap<String, bool>,
    /// What the page shown says in the status bar.
    status: Vec<String>,
    /// Where the menus are, and so whether the manager owns the window's look.
    bar: menu::Bar,
    #[cfg(target_os = "macos")]
    native_menu: Option<menu::NativeMenu>,
}

impl App {
    /// The manager in its own window: it installs its style and fonts, the
    /// chosen appearance and, on macOS, the system menu bar.
    pub fn new(ctx: &egui::Context, launch: Launch) -> App {
        style::install(ctx);
        let app = App::build(ctx, launch, menu::Bar::own());
        kit::set_column_widths(ctx, app.settings.column_widths.clone());
        style::set_appearance(ctx, app.settings.appearance);
        #[cfg(target_os = "macos")]
        let app = App { native_menu: menu::NativeMenu::install(ctx, &app.menu_state()), ..app };
        app
    }

    /// The manager inside another program's window, drawn with `show`
    /// each frame. It has its own look only while it draws, leaves zoom and
    /// the system menu bar to that program, and offers no appearance choice.
    pub fn embedded(ctx: &egui::Context, launch: Launch) -> App {
        App::build(ctx, launch, menu::Bar::Embedded)
    }

    fn build(ctx: &egui::Context, launch: Launch, bar: menu::Bar) -> App {
        let path = launch.settings;
        let mut toasts = Vec::new();
        let settings = match path.as_deref().map(saved::load) {
            Some(Ok(s)) => s,
            Some(Err(e)) => {
                toasts.push(Toast::new(ToastKind::Error, t!("window-settings-unreadable", error = e)));
                Settings::default()
            }
            None => Settings::default(),
        };
        crate::i18n::set_locale(settings.language.as_deref());
        let repaint = ctx.clone();
        let wake: Waker = Arc::new(move || repaint.request_repaint());
        let mut app = App {
            settings,
            path,
            servers: Vec::new(),
            alarms: alarms::Book::default(),
            view: View::Dashboard,
            pending: Vec::new(),
            toasts,
            confirm: None,
            add: None,
            search: SearchBox::default(),
            global: pages::Global::default(),
            wake,
            judged: None,
            about: false,
            logo: None,
            filter: String::new(),
            opened: BTreeMap::new(),
            status: Vec::new(),
            bar,
            #[cfg(target_os = "macos")]
            native_menu: None,
        };
        for s in app.settings.servers.clone() {
            app.open(&s);
        }
        if let Some((label, endpoint)) = launch.connect {
            if bar == menu::Bar::Page {
                app.insert(0, label, endpoint, String::new(), String::new());
                app.view = View::kept(&crate::host::shown());
            } else if !app.settings.servers.iter().any(|x| x.address == endpoint.address) {
                let at = app.servers.len();
                app.insert(at, label, endpoint, String::new(), String::new());
                app.view = View::Server(at, Page::Overview);
            }
        }
        if app.servers.is_empty() {
            app.add = Some(AddServer::default());
        }
        app
    }

    fn interval(&self) -> Duration {
        Duration::from_secs(self.settings.interval.clamp(1, 3600))
    }

    fn open(&mut self, s: &SavedServer) {
        self.insert(self.servers.len(), s.label.clone(), Endpoint::new(&s.address), s.name.clone(), s.user.clone());
    }

    /// Connect to a server, `at` its place in the list.
    fn insert(&mut self, at: usize, label: String, endpoint: Endpoint, known: String, user: String) {
        let conn = Connection::open(label, endpoint, self.interval(), self.wake.clone());
        let pages = pages::ServerPages { logon: pages::logon::State::of(user), ..Default::default() };
        self.servers.insert(at, Managed { conn, pages, finder: entries::Finder::default(), known, autoprint: autoprint::AutoPrint::default() });
    }

    /// Whether server `i` is the one this page is from, which stays.
    fn is_home(&self, i: usize) -> bool {
        self.bar == menu::Bar::Page && i == 0
    }

    fn save(&mut self) {
        let Some(p) = self.path.clone() else {
            self.toast(ToastKind::Error, t!("window-settings-no-home"));
            return;
        };
        if let Err(e) = saved::save(&p, &self.settings) {
            self.toast(ToastKind::Error, t!("window-settings-not-saved", error = e.to_string()));
        }
    }

    fn toast(&mut self, kind: ToastKind, text: impl Into<String>) {
        self.toasts.push(Toast::new(kind, text.into()));
    }

    /// Answers to changes: a note for each.
    fn collect(&mut self) {
        let mut done = Vec::new();
        self.pending.retain(|p| {
            let Some(m) = self.servers.iter().find(|m| m.conn.label == p.server) else { return false };
            match m.conn.answer(p.id) {
                Some(r) => {
                    done.push((p.server.clone(), p.label.clone(), r));
                    false
                }
                None => true,
            }
        });
        for (server, label, r) in done {
            match r {
                Ok(_) => self.toast(ToastKind::Done, t!("window-change-done", server = server, change = label)),
                Err(e) => self.toast(ToastKind::Error, t!("window-change-failed", server = server, change = label, error = e.to_string())),
            }
        }
        for m in &mut self.servers {
            if m.conn.link() != Link::Online {
                continue;
            }
            let label = m.conn.label.clone();
            for note in m.autoprint.pump(&mut m.conn, self.settings.printer_actions.get(&label)) {
                let (kind, text) = match note {
                    Ok(t) => (ToastKind::Done, t),
                    Err(t) => (ToastKind::Error, t),
                };
                self.toasts.push(Toast::new(kind, t!("window-change-done", server = label, change = text)));
            }
        }
        self.learn_names();
        if self.judged.is_none_or(|t| t.elapsed() > Duration::from_millis(500)) {
            self.judged = Some(Instant::now());
            let now = fleet::now_unix();
            for m in &self.servers {
                let snap = m.conn.snapshot();
                let c = alarms::conditions(&m.conn.link(), snap.as_deref(), &self.settings.rules);
                self.alarms.update(&m.conn.label, now, c);
            }
        }
    }

    /// Keep each server's name with its settings, so that it has its place
    /// in the sidebar when it does not answer.
    fn learn_names(&mut self) {
        let mut learned = false;
        for m in &mut self.servers {
            let Some(name) = m.conn.name().filter(|n| *n != m.known) else { continue };
            if let Some(s) = self.settings.servers.iter_mut().find(|s| s.label == m.conn.label) {
                s.name.clone_from(&name);
                learned = true;
            }
            m.known = name;
        }
        if learned && self.path.is_some() {
            self.save();
        }
    }

    /// Genesis is done, which ended the log on for it: the administrator
    /// logs on.
    fn set_up(&mut self, i: usize, g: &crate::model::Genesis) {
        let Some(m) = self.servers.get_mut(i) else { return };
        let admin = std::mem::take(&mut m.pages.genesis.admin);
        m.pages = pages::ServerPages { logon: pages::logon::State::of(admin), ..Default::default() };
        m.conn.refresh();
        let note = t!("window-set-up", server = m.conn.label, name = g.server, network = kit::xerox_number(u64::from(g.network)));
        self.view = View::Server(i, Page::Overview);
        self.toast(ToastKind::Done, note);
    }

    /// The log on for server `i`, in place of its pages.
    fn log_on(&mut self, ui: &mut egui::Ui, i: usize) {
        let Some(m) = self.servers.get_mut(i) else { return };
        let Some(user) = pages::logon::show(ui, &m.conn, &mut m.pages.logon) else { return };
        let label = &m.conn.label;
        if let Some(s) = self.settings.servers.iter_mut().find(|s| s.label == *label && s.user != user) {
            s.user = user;
            self.save();
        }
    }

    /// The server Log Off applies to: the one shown, or the one this page
    /// is from.
    fn logged_on(&self) -> Option<&Connection> {
        let i = match self.view {
            View::Server(i, _) => i,
            View::Dashboard | View::Alarms | View::Activity | View::Console | View::Settings if self.bar == menu::Bar::Page => 0,
            View::Dashboard | View::Alarms | View::Activity | View::Console | View::Settings => return None,
        };
        self.servers.get(i).map(|m| &m.conn).filter(|c| matches!(c.link(), Link::Online | Link::NotSetUp))
    }

    fn remove_server(&mut self, i: usize) {
        if i < self.servers.len() {
            let m = self.servers.remove(i);
            self.alarms.forget(&m.conn.label);
            self.settings.servers.retain(|s| s.label != m.conn.label);
            self.save();
            self.view = View::Dashboard;
            self.toast(ToastKind::Done, t!("window-removed-server", server = m.conn.label));
        }
    }

    /// What the menus need to know.
    fn menu_state(&self) -> menu::MenuState {
        menu::MenuState { server: matches!(self.view, View::Server(i, _) if !self.is_home(i)), logged_on: self.logged_on().is_some(), bar: self.bar, locale: crate::i18n::current() }
    }

    /// Do what a menu command (or its shortcut) asks.
    fn menu_action(&mut self, ctx: &egui::Context, a: menu::MenuAction) {
        use menu::MenuAction as M;
        let current = match self.view {
            View::Server(i, _) => Some(i),
            View::Dashboard | View::Alarms | View::Activity | View::Console | View::Settings => None,
        };
        match a {
            M::AddServer => self.add = Some(AddServer::default()),
            M::EditServer => {
                if let Some(i) = current {
                    self.edit_server(i);
                }
            }
            M::RemoveServer => {
                if let Some(m) = current.and_then(|i| self.servers.get(i)) {
                    self.confirm = Some(Confirm::forget(&m.conn.label));
                }
            }
            M::LogOff => self.logged_on().into_iter().for_each(Connection::log_off),
            M::Settings => self.view = View::Settings,
            M::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            M::Dashboard => self.view = View::Dashboard,
            M::Alarms => self.view = View::Alarms,
            M::Activity => self.view = View::Activity,
            M::Search => ctx.memory_mut(|m| m.request_focus(search_id())),
            M::Refresh => self.refresh(),
            M::ApiConsole => self.view = View::Console,
            M::About => self.about = true,
        }
    }

    /// The menus: the system menu bar on macOS, the window's own elsewhere,
    /// and their shortcuts.
    fn menus(&mut self, root: &mut egui::Ui) {
        let ctx = root.ctx().clone();
        let st = self.menu_state();
        let mut chosen = Vec::new();
        #[cfg(target_os = "macos")]
        if let Some(m) = &mut self.native_menu {
            m.refresh(&st);
            chosen.extend(m.take_actions());
        }
        if ctx.input(|i| i.focused) && self.add.is_none() && self.confirm.is_none() {
            chosen.extend(menu::shortcut(&ctx, &st));
        }
        for a in chosen {
            self.menu_action(&ctx, a);
        }
    }

    fn about_window(&mut self, ctx: &egui::Context) {
        if !self.about {
            return;
        }
        if self.logo.is_none() {
            self.logo = picture::pixels(ICON).map(|image| picture::texture(ctx, "logo", image));
        }
        let mut open = true;
        widgets::dialog(&t!("window-about-title"), &mut open).show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                if let Some(logo) = &self.logo {
                    ui.add(egui::Image::new((logo.id(), egui::Vec2::splat(64.))));
                    ui.add_space(style::GAP);
                }
                ui.label(widgets::strong(ui, t!("window-about-version", version = env!("DRONGO_VERSION"))));
            });
        });
        self.about = open;
    }

    fn refresh(&mut self) {
        for m in &self.servers {
            m.conn.refresh();
        }
    }

    fn edit_server(&mut self, i: usize) {
        if let Some(m) = self.servers.get(i) {
            self.add = Some(AddServer { label: m.conn.label.clone(), address: m.conn.endpoint.address.clone(), error: None, editing: Some(i) });
        }
    }

    /// The bar across the top: the menus (in the system's own bar on
    /// macOS), the search field and the open alarms.
    fn top_bar(&mut self, root: &mut egui::Ui) {
        let ctx = root.ctx().clone();
        let st = self.menu_state();
        let frame = egui::Frame::new().fill(style::chrome_fill(root.visuals())).inner_margin(egui::Margin::symmetric(8, 0));
        egui::Panel::top("top").exact_size(30.).frame(frame).show(root, |ui| {
            let row = ui.max_rect();
            let mut left = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)));
            if self.bar != menu::Bar::Native {
                if let Some(a) = menu::menu_bar(&mut left, &st) {
                    self.menu_action(&ctx, a);
                }
            }
            let mut right = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::right_to_left(egui::Align::Center)));
            right.spacing_mut().item_spacing.x = 14.;
            let counts = self.alarms.counts();
            let all: usize = counts.values().sum();
            if all > 0 {
                let serious = counts.keys().any(|s| *s >= Severity::Major);
                let color = if serious { style::error(right.visuals()) } else { style::warn(right.visuals()) };
                let text = widgets::strong(&right, t!("window-alarm-count", count = all)).color(color);
                if right.add(egui::Button::new(text).frame(false)).clicked() {
                    self.view = View::Alarms;
                }
            }
            self.search(&mut right);
        });
    }

    /// Every server by organization and domain; a server whose name is not
    /// known yet has neither.
    fn tree(&self) -> BTreeMap<String, BTreeMap<String, Vec<usize>>> {
        let mut t: BTreeMap<String, BTreeMap<String, Vec<usize>>> = BTreeMap::new();
        for (i, m) in self.servers.iter().enumerate() {
            let (_, domain, organization) = m.place();
            t.entry(organization).or_default().entry(domain).or_default().push(i);
        }
        for servers in t.values_mut().flat_map(BTreeMap::values_mut) {
            servers.sort_by_key(|i| self.servers.get(*i).map(|m| m.place().0.to_lowercase()));
        }
        t
    }

    /// The mark of the worst trouble among some servers.
    fn trouble(&self, v: &egui::Visuals, servers: &[usize]) -> Option<egui::Color32> {
        let worst = servers.iter().filter_map(|i| self.alarms.worst(&self.servers.get(*i)?.conn.label)).max()?;
        Some(if worst >= Severity::Major { style::error(v) } else { style::amber(v) })
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        use frame::{at_right, name_row, twist};
        ui.spacing_mut().item_spacing.y = 0.;
        ui.add_space(6.);
        let open = self.alarms.open().iter().filter(|a| a.acknowledged.is_none()).count();
        for (v, name) in [(View::Dashboard, t!("page-names-dashboard")), (View::Alarms, t!("page-names-alarms")), (View::Activity, t!("page-names-activity")), (View::Console, t!("page-names-console")), (View::Settings, t!("page-names-settings"))] {
            let r = name_row(ui, 12., RichText::new(name), self.view == v);
            if v == View::Alarms && open > 0 {
                let color = style::error(ui.visuals());
                ui.painter().text(egui::pos2(r.rect.right() - 10., r.rect.center().y), egui::Align2::RIGHT_CENTER, open, style::strong_font(ui), color);
            }
            if r.clicked() {
                self.view = v;
            }
        }
        ui.add_space(8.);
        ui.horizontal(|ui| {
            ui.add_space(12.);
            widgets::caption(ui, &t!("window-sidebar-servers"));
            frame::right(ui, |ui| {
                ui.add_space(4.);
                let plus = RichText::new("+").small().color(style::secondary(ui.visuals()));
                let r = ui.add(egui::Button::new(plus).frame_when_inactive(false).min_size(egui::vec2(18., 0.)).small()).on_hover_text(t!("window-add-server-title"));
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, t!("window-add-server-title")));
                if r.clicked() {
                    self.add = Some(AddServer::default());
                }
            });
        });
        ui.add_space(4.);
        egui::Frame::new().inner_margin(egui::Margin { left: 12, right: 10, top: 0, bottom: 5 }).show(ui, |ui| {
            kit::filter(ui, &mut self.filter, &t!("window-filter"), f32::INFINITY);
        });
        let filter = self.filter.trim().to_string();
        let tree = self.tree();
        let mut go = None;
        let mut flip: Vec<(String, bool)> = Vec::new();
        let shown = |i: &usize| filter.is_empty() || self.servers.get(*i).is_some_and(|m| kit::matches(&filter, &m.name()));
        let current = match self.view {
            View::Server(i, _) => Some(i),
            View::Dashboard | View::Alarms | View::Activity | View::Console | View::Settings => None,
        };
        let few = self.servers.len() <= 20;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let quiet = style::secondary(ui.visuals());
            // A row that opens: its triangle, name, count and mark.
            let branch = |ui: &mut egui::Ui, key: &str, name: &str, x: f32, servers: &[usize], flip: &mut Vec<(String, bool)>| -> bool {
                let holds = current.is_some_and(|i| servers.contains(&i));
                let is_open = !filter.is_empty() || self.opened.get(key).copied().unwrap_or(few || holds);
                let r = name_row(ui, x + 12., RichText::new(name), false);
                twist(ui, egui::pos2(r.rect.left() + x + 4., r.rect.center().y), is_open);
                let left = at_right(ui, r.rect, 10., &servers.len().to_string(), quiet);
                if let Some(c) = self.trouble(ui.visuals(), servers) {
                    ui.painter().circle_filled(egui::pos2(left - 11., r.rect.center().y), 4., c);
                }
                if r.clicked() {
                    flip.push((key.to_string(), !is_open));
                }
                is_open
            };
            for (organization, domains) in &tree {
                let of_org: Vec<usize> = domains.values().flatten().copied().filter(shown).collect();
                if of_org.is_empty() {
                    continue;
                }
                if !organization.is_empty() && !branch(ui, organization, organization, 12., &of_org, &mut flip) {
                    continue;
                }
                for (domain, servers) in domains {
                    let servers: Vec<usize> = servers.iter().copied().filter(shown).collect();
                    if servers.is_empty() {
                        continue;
                    }
                    if !domain.is_empty() && !branch(ui, &format!("{domain}:{organization}"), domain, 24., &servers, &mut flip) {
                        continue;
                    }
                    for i in servers {
                        self.server_rows(ui, i, &mut go, &mut flip);
                    }
                }
            }
            if self.servers.is_empty() {
                ui.horizontal(|ui| {
                    ui.add_space(4.);
                    ui.horizontal(|ui| {
                        ui.add_space(8.);
                        widgets::quiet(ui, t!("window-no-servers"));
                    });
                });
            }
        });
        self.opened.extend(flip);
        match go {
            Some(Go::View(v)) => self.view = v,
            Some(Go::Edit(i)) => self.edit_server(i),
            Some(Go::Remove(i)) => self.confirm = self.servers.get(i).map(|m| Confirm::forget(&m.conn.label)),
            None => {}
        }
    }

    /// A server in the sidebar and, when it is open, its pages, each with
    /// the state of its service.
    fn server_rows(&self, ui: &mut egui::Ui, i: usize, go: &mut Option<Go>, flip: &mut Vec<(String, bool)>) {
        let Some(m) = self.servers.get(i) else { return };
        let here = matches!(self.view, View::Server(j, _) if j == i);
        let key = format!("server {}", m.conn.label);
        let is_open = self.opened.get(&key).copied().unwrap_or(here);
        let name = m.place().0;
        let name = if here { widgets::strong(ui, name) } else { RichText::new(name) };
        let r = frame::name_row(ui, 53., name, here && !is_open);
        frame::twist(ui, egui::pos2(r.rect.left() + 41., r.rect.center().y), is_open);
        let mark = egui::pos2(r.rect.right() - 14., r.rect.center().y);
        let link = m.conn.link();
        match kit::server_lamp(ui.visuals(), &link, self.alarms.worst(&m.conn.label)) {
            Some(c) if c != style::ok(ui.visuals()) => drop(ui.painter().circle_filled(mark, 4., c)),
            Some(_) | None => {}
        }
        if r.clicked() {
            let on_twist = r.interact_pointer_pos().is_some_and(|p| p.x < r.rect.left() + 49.);
            if on_twist {
                flip.push((key, !is_open));
            } else {
                flip.push((key, true));
                *go = Some(Go::View(View::Server(i, Page::Overview)));
            }
        }
        r.context_menu(|ui| {
            if self.is_home(i) {
                return ui.close();
            }
            if ui.button(t!("window-edit-server")).clicked() {
                *go = Some(Go::Edit(i));
            }
            if ui.button(t!("window-remove-server")).clicked() {
                *go = Some(Go::Remove(i));
            }
        });
        if !is_open {
            return;
        }
        let snap = m.conn.snapshot();
        let alarms = self.alarms.open();
        for p in Page::ALL.into_iter().filter(|p| !p.hidden(&m.conn)) {
            let r = frame::name_row(ui, 55., RichText::new(p.label()), self.view == View::Server(i, p));
            let at = egui::pos2(r.rect.right() - 14., r.rect.center().y);
            if let Some(s) = p.service().and_then(|a| snap.as_ref()?.service(a)) {
                let alarm = alarms.iter().any(|a| a.server == m.conn.label && a.acknowledged.is_none() && a.condition.service() == Some(&s.acronym));
                match pages::services::Health::of(s, alarm) {
                    h @ (pages::services::Health::Alarm | pages::services::Health::Stopped) => h.paint(ui, at),
                    pages::services::Health::Started | pages::services::Health::Disabled => {}
                }
            }
            if r.clicked() {
                *go = Some(Go::View(View::Server(i, p)));
            }
        }
    }

    fn status_bar(&self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 18.;
            let mut said = self.status.clone();
            match self.view {
                View::Server(i, _) => said.insert(0, self.servers.get(i).map(Managed::name).unwrap_or_default()),
                View::Dashboard | View::Alarms | View::Activity | View::Console | View::Settings => {
                    let online = self.servers.iter().filter(|m| m.conn.link() == Link::Online).count();
                    said.insert(0, t!("window-servers-online", online = online, total = self.servers.len()));
                }
            }
            for s in said.iter().filter(|s| !s.is_empty()) {
                widgets::quiet(ui, s);
            }
            frame::right(ui, |ui| {
                let newest = match self.view {
                    View::Server(i, _) => self.servers.get(i).and_then(|m| m.conn.polled()),
                    View::Dashboard | View::Alarms | View::Activity | View::Console | View::Settings => self.servers.iter().filter_map(|m| m.conn.polled()).min(),
                };
                if let Some(d) = newest {
                    widgets::quiet(ui, t!("window-updated-at", time = kit::clock(fleet::now_unix() - i64::try_from(d.as_secs()).unwrap_or(0))));
                }
            });
        });
    }

    fn page(&mut self, ui: &mut egui::Ui) {
        self.status.clear();
        match self.view {
            View::Dashboard => pages::dashboard::show(ui, &mut self.servers, &self.alarms, &mut self.global, &mut self.view),
            View::Alarms => {
                self.status = pages::alarms::show(ui, &self.servers, &mut self.alarms, &mut self.global, &mut self.view, &mut self.confirm);
            }
            View::Activity => self.status = pages::activity::show(ui, &self.servers, &mut self.global),
            View::Console => pages::console::show(ui, &mut self.servers, &mut self.global),
            View::Settings => {
                let own_look = self.bar != menu::Bar::Embedded;
                if pages::preferences::show(ui, &mut self.settings, own_look) {
                    crate::i18n::set_locale(self.settings.language.as_deref());
                    for m in &self.servers {
                        m.conn.set_interval(self.interval());
                    }
                    if own_look {
                        style::set_appearance(ui.ctx(), self.settings.appearance);
                    }
                    self.save();
                }
            }
            View::Server(i, page) => {
                let Some(m) = self.servers.get_mut(i) else {
                    self.view = View::Dashboard;
                    return;
                };
                let link = m.conn.link();
                if matches!(link, Link::LoggedOff(_)) {
                    return self.log_on(ui, i);
                }
                if link == Link::NotSetUp {
                    if let Some(g) = pages::genesis::show(ui, &mut m.conn, &mut m.pages.genesis) {
                        self.set_up(i, &g);
                    }
                    return;
                }
                // A page hidden from the sidebar (the server isn't online, or
                // its service is disabled) shows the Overview instead.
                let page = if page.hidden(&m.conn) { Page::Overview } else { page };
                let Some(snap) = m.conn.snapshot() else {
                    pages::waiting(ui, &m.conn);
                    return;
                };
                let actions = self.settings.printer_actions.entry(m.conn.label.clone()).or_default();
                let before = actions.clone();
                let mut kept = kit::Kept { searches: self.settings.searches.clone(), save_as: self.settings.save_as };
                let kept_before = kept.clone();
                let alarms = self.alarms.open().into_iter().filter(|a| a.server == m.conn.label).cloned().collect();
                let server_domain = pages::chs::domain_part(&snap.info.name).to_string();
                let mut here = Here::new(&mut m.conn, snap, &mut self.pending, &mut self.confirm, actions, &mut kept, &mut m.finder, alarms);
                pages::show(ui, page, &mut here, &mut m.pages);
                let go = here.go.take();
                self.status = std::mem::take(&mut here.status);
                let notes = std::mem::take(&mut here.notes);
                let changed = *here.printer_actions != before;
                for note in notes {
                    match note {
                        Ok(text) => self.toasts.push(Toast::new(ToastKind::Done, text)),
                        Err(text) => self.toasts.push(Toast::new(ToastKind::Error, text)),
                    }
                }
                match go {
                    Some(kit::Go::Page(p)) => self.view = View::Server(i, p),
                    Some(kit::Go::Log(source)) => {
                        m.pages.log = pages::log::State::only(source);
                        self.view = View::Server(i, Page::Log);
                    }
                    Some(kit::Go::Alarms) => self.view = View::Alarms,
                    Some(kit::Go::AddWorkstation(processor)) => {
                        m.pages.chs.add_workstation(processor, server_domain);
                        self.view = View::Server(i, Page::Clearinghouse);
                    }
                    None => {}
                }
                if changed || kept != kept_before {
                    self.settings.searches = kept.searches;
                    self.settings.save_as = kept.save_as;
                    self.settings.printer_actions.retain(|_, a| !a.is_empty());
                    self.save();
                }
            }
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        if let Some(c) = &mut self.confirm {
            match kit::confirm_dialog(ctx, c) {
                Some(true) => {
                    if let Some(c) = self.confirm.take() {
                        self.run_confirmed(c);
                    }
                }
                Some(false) => self.confirm = None,
                None => {}
            }
        }
        self.add_dialog(ctx);
    }

    fn run_confirmed(&mut self, c: Confirm) {
        if let Some(label) = c.forget {
            if let Some(i) = self.servers.iter().position(|m| m.conn.label == label) {
                self.remove_server(i);
            }
            return;
        }
        let Some(m) = self.servers.iter_mut().find(|m| m.conn.label == c.server) else { return };
        for (method, params) in c.calls {
            let id = m.conn.change(c.done.clone(), &method, params);
            self.pending.push(Pending { server: c.server.clone(), id, label: c.done.clone() });
        }
    }

    fn add_dialog(&mut self, ctx: &egui::Context) {
        let Some(a) = &mut self.add else { return };
        let mut open = true;
        let mut decision = None;
        let title = if a.editing.is_some() { t!("window-edit-server-title") } else { t!("window-add-server-title") };
        widgets::dialog(&title, &mut open).default_width(420.).show(ctx, |ui| {
            widgets::form(ui, "add-server", |ui| {
                widgets::row(ui, &t!("window-server-name"), |ui| ui.add(widgets::text_edit(&mut a.label).desired_width(260.)));
                widgets::row(ui, &t!("window-server-address"), |ui| ui.add(widgets::text_edit(&mut a.address).hint_text("localhost:3336").desired_width(260.)));
            });
            if let Some(e) = &a.error {
                widgets::warning(ui, e);
            }
            ui.add_space(8.);
            let ok = !a.address.trim().is_empty();
            decision = widgets::dialog_buttons(ui, &if a.editing.is_some() { t!("window-save") } else { t!("window-add") }, ok, false);
        });
        if !open || decision == Some(false) {
            self.add = None;
            return;
        }
        if decision != Some(true) {
            return;
        }
        let address = a.address.trim().to_string();
        if !address.rsplit_once(':').is_some_and(|(h, p)| !h.is_empty() && p.parse::<u16>().is_ok()) {
            a.error = Some(t!("window-bad-address"));
            return;
        }
        let label = if a.label.trim().is_empty() { address.clone() } else { a.label.trim().to_string() };
        let editing = a.editing;
        let taken = self.servers.iter().enumerate().any(|(i, m)| m.conn.label.eq_ignore_ascii_case(&label) && Some(i) != editing);
        if taken {
            a.error = Some(t!("window-server-name-taken", server = label));
            return;
        }
        let s = SavedServer { label, address, ..SavedServer::default() };
        self.add = None;
        match editing {
            Some(i) if i < self.servers.len() => {
                let old = self.servers.remove(i).conn.label;
                self.alarms.forget(&old);
                self.settings.servers.retain(|x| x.label != old);
                self.settings.servers.push(s.clone());
                self.open(&s);
                if let Some(last) = self.servers.pop() {
                    self.servers.insert(i, last);
                }
                self.view = View::Server(i, Page::Overview);
            }
            Some(_) | None => {
                self.settings.servers.push(s.clone());
                self.open(&s);
                self.view = View::Server(self.servers.len() - 1, Page::Overview);
            }
        }
        self.save();
    }

    /// The search field, and under it, while it is typed in, the places
    /// that match.
    fn search(&mut self, ui: &mut egui::Ui) {
        const WIDTH: f32 = 340.;
        let id = search_id();
        let ctx = ui.ctx().clone();
        // The arrows choose among the results, whatever they do in a field.
        let typing = ctx.memory(|m| m.has_focus(id));
        let key = |k| typing && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, k));
        let (down, up, enter, escape) = (key(egui::Key::ArrowDown), key(egui::Key::ArrowUp), key(egui::Key::Enter), key(egui::Key::Escape));
        let r = kit::filter_as(ui, Some(id), &mut self.search.text, &t!("window-search"), WIDTH);
        if r.changed() || r.gained_focus() {
            self.search.chosen = 0;
            self.search.open = true;
        }
        if escape {
            self.search.open = false;
            r.surrender_focus();
        }
        if !self.search.open {
            return;
        }
        let entries = pages::search_entries(&self.servers);
        let hits: Vec<&pages::Entry> = entries.iter().filter(|e| kit::matches(&self.search.text, &e.text)).take(12).collect();
        let last = hits.len().saturating_sub(1);
        if down {
            self.search.chosen = (self.search.chosen + 1).min(last);
        }
        if up {
            self.search.chosen = self.search.chosen.saturating_sub(1);
        }
        let mut go = if enter { hits.get(self.search.chosen).map(|e| e.view) } else { None };
        let list = egui::Area::new(id.with("found")).order(egui::Order::Foreground).fixed_pos(r.rect.left_bottom() + egui::vec2(0., 2.)).show(&ctx, |ui| {
            egui::Frame::popup(ui.style()).inner_margin(egui::Margin::same(1)).show(ui, |ui| {
                ui.set_width(r.rect.width() - 4.);
                ui.spacing_mut().item_spacing.y = 0.;
                for (n, e) in hits.iter().enumerate() {
                    if frame::name_row(ui, 8., RichText::new(&e.text), n == self.search.chosen).clicked() {
                        go = Some(e.view);
                    }
                }
                if hits.is_empty() {
                    ui.add_space(4.);
                    ui.horizontal(|ui| {
                        ui.add_space(8.);
                        widgets::quiet(ui, t!("window-nothing-matches"));
                    });
                    ui.add_space(4.);
                }
            });
        });
        let pressed = ctx.input(|i| i.pointer.any_pressed());
        if let Some(v) = go {
            self.view = v;
            self.search = SearchBox::default();
            r.surrender_focus();
        } else if pressed && !list.response.contains_pointer() && !r.contains_pointer() {
            self.search.open = false;
        }
    }
}

/// The search field's id: the menu's Search gives it the focus.
fn search_id() -> egui::Id {
    egui::Id::unique("drongo-manager-search")
}

impl eframe::App for App {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(root);
    }
}

impl App {
    /// Draw the whole manager in `root` (a window's or a viewport's) and
    /// handle what happened since the last frame.
    pub fn show(&mut self, root: &mut egui::Ui) {
        if self.bar != menu::Bar::Embedded {
            return self.draw(root);
        }
        if let Some(host) = style::borrow(root) {
            self.draw(root);
            host.restore(root.ctx());
        }
    }

    fn draw(&mut self, root: &mut egui::Ui) {
        let ctx = root.ctx().clone();
        menu::edit_events(&ctx);
        kit::part_fields(&ctx);
        if ctx.input(|i| !i.events.is_empty()) {
            self.servers.iter().for_each(|m| m.conn.endpoint.touch());
        }
        self.collect();
        if self.bar == menu::Bar::Page {
            crate::host::show(&self.view.slug());
        }
        // A page belongs to whoever logs on to its server.
        let page = egui::Frame::new().fill(style::page_fill(root.visuals()));
        if self.bar == menu::Bar::Page {
            match self.servers.first().map(|m| m.conn.link()) {
                Some(Link::LoggedOff(name)) => {
                    if name.is_empty() {
                        // Whoever logs on is here to set it up.
                        self.view = View::Server(0, Page::Overview);
                    }
                    egui::CentralPanel::default().frame(page).show(root, |ui| self.log_on(ui, 0));
                    return kit::toasts(&ctx, &mut self.toasts);
                }
                Some(Link::Connecting) => return drop(egui::CentralPanel::default().frame(page).show(root, |_| {})),
                Some(Link::Online | Link::NotSetUp | Link::Unreachable(_)) | None => {}
            }
        }
        self.menus(root);
        self.top_bar(root);
        let chrome = egui::Frame::new().fill(style::chrome_fill(root.visuals()));
        egui::Panel::bottom("status").exact_size(24.).frame(chrome.inner_margin(egui::Margin::symmetric(12, 0))).show(root, |ui| self.status_bar(ui));
        egui::Panel::left("servers").resizable(true).default_size(234.).size_range(180.0..=420.).frame(chrome).show(root, |ui| self.sidebar(ui));
        egui::CentralPanel::default().frame(page).show(root, |ui| {
            ui.spacing_mut().item_spacing.y = 0.;
            self.page(ui);
        });
        self.dialogs(&ctx);
        self.about_window(&ctx);
        kit::toasts(&ctx, &mut self.toasts);
        // Column widths dragged are saved once the drag ends.
        if !ctx.input(|i| i.pointer.any_down()) {
            let widths = kit::column_widths(&ctx);
            if !widths.is_empty() && widths != self.settings.column_widths {
                self.settings.column_widths = widths;
                self.save();
            }
        }
        // Ages ("2 s ago") move on even when nothing arrives.
        ctx.request_repaint_after(Duration::from_secs(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(ctx: &egui::Context, app: &mut App) {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280., 800.))), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| app.show(ui));
        out.textures_delta.clear();
    }

    #[test]
    fn a_page_loaded_again_comes_back_to_where_it_was() {
        let all = [View::Dashboard, View::Alarms, View::Activity, View::Console, View::Settings];
        for v in all.into_iter().chain(Page::ALL.map(|p| View::Server(0, p))) {
            assert_eq!(View::kept(&v.slug()), v);
        }
        assert_eq!(View::kept(&View::Server(1, Page::Log).slug()), View::Dashboard, "another server is not there yet");
    }

    #[test]
    fn linux_desktops_find_the_windows_icon_by_its_menu_entry() {
        let entry = include_str!("../../../packaging/drongo-manager.desktop");
        let id = viewport().app_id.unwrap_or_default();
        assert!(entry.lines().any(|l| l.strip_prefix("StartupWMClass=") == Some(&id)), "the menu entry does not name the window's app id, {id:?}");
    }

    #[test]
    fn inside_another_program_the_manager_leaves_its_style_alone_and_keeps_its_menus_in_view() {
        let ctx = egui::Context::default();
        let before = ctx.global_style();
        let mut app = App::embedded(&ctx, Launch::default());
        frame(&ctx, &mut app);
        frame(&ctx, &mut app);
        assert_eq!(*ctx.global_style(), *before, "the host program's style is kept");
        assert!(app.path.is_none(), "with no settings file nothing is read or written");
        let st = app.menu_state();
        assert_eq!(st.bar, menu::Bar::Embedded);
        let own = App::new(&egui::Context::default(), Launch::default());
        assert_ne!(own.bar, menu::Bar::Embedded);
    }

    #[test]
    fn about_shows_the_logo_centered_above_the_version_inside_another_program_too() {
        let ctx = egui::Context::default();
        let mut app = App::embedded(&ctx, Launch { settings: None, ..Launch::default() });
        (app.add, app.about) = (None, true);
        (0..3).for_each(|_| frame(&ctx, &mut app));
        let logo = app.logo.as_ref().unwrap().id();
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280., 800.))), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| app.show(ui));
        out.textures_delta.clear();
        let version = t!("window-about-version", version = env!("DRONGO_VERSION"));
        let picture = out.shapes.iter().find(|s| s.shape.texture_id() == logo).unwrap().shape.visual_bounding_rect();
        let words = out.shapes.iter().find_map(|s| if let egui::Shape::Text(t) = &s.shape { (t.galley.text() == version).then(|| s.shape.visual_bounding_rect()) } else { None }).unwrap();
        assert!(picture.bottom() < words.top() && (picture.center().x - words.center().x).abs() < 2. && (picture.center().x - 640.).abs() < 2., "{picture:?} {words:?}");
    }
}
