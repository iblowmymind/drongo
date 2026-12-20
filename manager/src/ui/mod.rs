//! The manager's window: a menu bar and toolbar, the inventory of
//! servers down the left, the chosen page in the middle and a status bar
//! at the foot.  Pages live in `pages`; what they share in `kit`.

pub mod icons;
pub mod kit;
pub mod menu;
pub mod pages;
pub mod style;
pub mod widgets;

use crate::alarms::{self, Severity};
use crate::client::Endpoint;
use crate::fleet::{self, Connection, Link, Waker};
use crate::saved::{self, SavedServer, Settings};
use eframe::egui::{self, RichText};
use icons::Icon;
use kit::{Confirm, Here, Pending, Toast, ToastKind};
use pages::Page;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How the window starts.
#[derive(Default)]
pub struct Launch {
    /// A server to add for this run (`--connect host:port --token …`).
    pub connect: Option<SavedServer>,
    /// The file that keeps saved servers and preferences (`saved::path()`
    /// for the manager's own window); None keeps nothing between runs.
    pub settings: Option<PathBuf>,
}

/// Open the manager; returns when it is closed.
pub fn run(launch: Launch) -> Result<(), String> {
    let viewport = egui::ViewportBuilder::default().with_title("Drongo Manager").with_inner_size([1280.0, 800.0]).with_min_inner_size([900.0, 560.0]);
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native("Drongo Manager", options, Box::new(move |cc| Ok(Box::new(App::new(&cc.egui_ctx, launch))))).map_err(|e| format!("cannot open a window ({e})"))
}

/// What the middle of the window shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Dashboard,
    Alarms,
    Activity,
    Console,
    Preferences,
    Server(usize, Page),
}

/// One managed server: its connection and its pages' state.
pub struct Managed {
    pub conn: Connection,
    pub pages: pages::ServerPages,
    pub expanded: bool,
}

/// The Add Server dialog.
#[derive(Default)]
struct AddServer {
    label: String,
    address: String,
    token: String,
    error: Option<String>,
    /// Editing the server at this index rather than adding one.
    editing: Option<usize>,
}

/// The Go To palette.
#[derive(Default)]
struct Palette {
    query: String,
    chosen: usize,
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
    palette: Option<Palette>,
    global: pages::Global,
    wake: Waker,
    /// The last time alarms were worked out.
    judged: Option<Instant>,
    /// The About window is open.
    about: bool,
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
        style::set_appearance(ctx, app.settings.appearance);
        #[cfg(target_os = "macos")]
        let app = App { native_menu: menu::NativeMenu::install(ctx, &app.menu_state()), ..app };
        app
    }

    /// The manager inside another program's window, drawn with `show`
    /// each frame. It leaves the context's style, fonts, zoom and the
    /// system menu bar to that program, and offers no appearance choice.
    pub fn embedded(ctx: &egui::Context, launch: Launch) -> App {
        App::build(ctx, launch, menu::Bar::Embedded)
    }

    fn build(ctx: &egui::Context, launch: Launch, bar: menu::Bar) -> App {
        let path = launch.settings;
        let mut toasts = Vec::new();
        let settings = match path.as_deref().map(saved::load) {
            Some(Ok(s)) => s,
            Some(Err(e)) => {
                toasts.push(Toast::new(ToastKind::Error, format!("Your saved servers could not be read, so none are shown. Nothing was overwritten. ({e})")));
                Settings::default()
            }
            None => Settings::default(),
        };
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
            palette: None,
            global: pages::Global::default(),
            wake,
            judged: None,
            about: false,
            bar,
            #[cfg(target_os = "macos")]
            native_menu: None,
        };
        for s in app.settings.servers.clone() {
            app.open(&s);
        }
        if let Some(s) = launch.connect {
            if !app.settings.servers.iter().any(|x| x.address == s.address) {
                app.open(&s);
                app.view = View::Server(app.servers.len() - 1, Page::Overview);
            }
        }
        if app.servers.is_empty() {
            app.add = Some(AddServer { address: "localhost:3335".into(), ..AddServer::default() });
        }
        app
    }

    fn interval(&self) -> Duration {
        Duration::from_secs(self.settings.interval.clamp(1, 3600))
    }

    fn open(&mut self, s: &SavedServer) {
        let conn = Connection::open(s.label.clone(), Endpoint { address: s.address.clone(), token: s.token.clone() }, self.interval(), self.wake.clone());
        self.servers.push(Managed { conn, pages: pages::ServerPages::default(), expanded: self.servers.is_empty() });
    }

    fn save(&mut self) {
        let Some(p) = self.path.clone() else {
            self.toast(ToastKind::Error, "Settings can't be saved: there is no home folder.");
            return;
        };
        if let Err(e) = saved::save(&p, &self.settings) {
            self.toast(ToastKind::Error, format!("Settings could not be saved: {e}"));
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
                Ok(_) => self.toast(ToastKind::Done, format!("{server}: {label}")),
                Err(e) => self.toast(ToastKind::Error, format!("{server}: {label} failed. {e}")),
            }
        }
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

    /// Genesis is done: keep the admin token it gave in place of the
    /// setup token, and connect with it.
    fn set_up(&mut self, i: usize, g: &crate::model::Genesis) {
        let (interval, wake) = (self.interval(), self.wake.clone());
        let Some(m) = self.servers.get_mut(i) else { return };
        let label = m.conn.label.clone();
        let endpoint = Endpoint { address: m.conn.endpoint.address.clone(), token: g.token.clone() };
        m.conn = Connection::open(label.clone(), endpoint, interval, wake);
        m.pages = pages::ServerPages::default();
        let kept = self.settings.servers.iter_mut().find(|s| s.label == label).map(|s| s.token.clone_from(&g.token)).is_some();
        if kept {
            self.save();
        }
        self.view = View::Server(i, Page::Overview);
        let note = if kept { "its admin token is saved in place of the setup token" } else { "its admin token is used for this run only; add the server to keep it" };
        self.toast(ToastKind::Done, format!("{label} is set up as {} on network {}; {note}.", g.server, kit::xerox_number(u64::from(g.network))));
    }

    fn remove_server(&mut self, i: usize) {
        if i < self.servers.len() {
            let m = self.servers.remove(i);
            self.alarms.forget(&m.conn.label);
            self.settings.servers.retain(|s| s.label != m.conn.label);
            self.save();
            self.view = View::Dashboard;
            self.toast(ToastKind::Done, format!("Removed {}. Nothing on the server changed.", m.conn.label));
        }
    }

    /// What the menus need to know.
    fn menu_state(&self) -> menu::MenuState {
        menu::MenuState { server: matches!(self.view, View::Server(..)), appearance: self.settings.appearance, bar: self.bar }
    }

    /// Do what a menu command (or its shortcut) asks.
    fn menu_action(&mut self, ctx: &egui::Context, a: menu::MenuAction) {
        use menu::MenuAction as M;
        let current = match self.view {
            View::Server(i, _) => Some(i),
            View::Dashboard | View::Alarms | View::Activity | View::Console | View::Preferences => None,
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
            M::Preferences => self.view = View::Preferences,
            M::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            M::Dashboard => self.view = View::Dashboard,
            M::Alarms => self.view = View::Alarms,
            M::Activity => self.view = View::Activity,
            M::GoTo => self.palette = if self.palette.is_some() { None } else { Some(Palette::default()) },
            M::Refresh => self.refresh(),
            M::Appearance(a) => {
                self.settings.appearance = a;
                style::set_appearance(ctx, a);
                self.save();
            }
            M::Page(p) => {
                if let Some(i) = current {
                    self.view = View::Server(i, p);
                }
            }
            M::ApiConsole => self.view = View::Console,
            M::CopyAlarms => {
                ctx.copy_text(pages::alarms::csv(&self.alarms));
                self.toast(ToastKind::Done, "Copied the open alarms as CSV.");
            }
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
        if self.bar != menu::Bar::Native {
            egui::Panel::top("menu").show(root, |ui| chosen.extend(menu::menu_bar(ui, &st)));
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
        let mut open = true;
        widgets::dialog("About Drongo Manager", &mut open).show(ctx, |ui| {
            ui.label(widgets::strong(ui, format!("Drongo Manager {}", env!("CARGO_PKG_VERSION"))));
            widgets::hint(ui, "Drongo Manager looks after your Drongo servers. To add one you need its address and a token, which you make at the server's Executive with Add Management Token.");
        });
        self.about = open;
    }

    fn refresh(&mut self) {
        for m in &mut self.servers {
            m.conn.refresh();
        }
    }

    fn edit_server(&mut self, i: usize) {
        if let Some(m) = self.servers.get(i) {
            let token = self.settings.servers.iter().find(|s| s.label == m.conn.label).map(|s| s.token.clone()).unwrap_or_default();
            self.add = Some(AddServer { label: m.conn.label.clone(), address: m.conn.endpoint.address.clone(), token, error: None, editing: Some(i) });
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            if widgets::icon_text_button(ui, Icon::Plus, "Add Server", false, false).clicked() {
                self.add = Some(AddServer::default());
            }
            if widgets::icon_text_button(ui, Icon::Refresh, "Refresh", false, false).on_hover_text("Refresh every server now (F5)").clicked() {
                self.refresh();
            }
            let mut secs = self.settings.interval;
            egui::ComboBox::from_id_salt("interval")
                .selected_text(format!("Every {}", kit::duration(i64::try_from(secs).unwrap_or(5))))
                .show_ui(ui, |ui| {
                    for s in [2u64, 5, 10, 30, 60, 300] {
                        ui.selectable_value(&mut secs, s, format!("Every {}", kit::duration(i64::try_from(s).unwrap_or(5))));
                    }
                });
            if secs != self.settings.interval {
                self.settings.interval = secs;
                for m in &self.servers {
                    m.conn.set_interval(self.interval());
                }
                self.save();
            }
            ui.add_space(16.);
            let shortcut = widgets::shortcut_text(ui.ctx(), &egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::K));
            let go = widgets::icon_text_button(ui, Icon::Search, &format!("Go to a page, server, printer, drawer…   {shortcut}"), true, false);
            if go.clicked() {
                self.palette = Some(Palette::default());
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let counts = self.alarms.counts();
                let bad = counts.get(&Severity::Critical).copied().unwrap_or(0) + counts.get(&Severity::Major).copied().unwrap_or(0);
                let other = counts.get(&Severity::Minor).copied().unwrap_or(0) + counts.get(&Severity::Warning).copied().unwrap_or(0);
                let text = match (bad, other) {
                    (0, 0) => "No alarms".to_string(),
                    (b, 0) => format!("{b} alarm{}", kit::plural(b)),
                    (0, o) => format!("{o} warning{}", kit::plural(o)),
                    (b, o) => format!("{b} alarm{}, {o} warning{}", kit::plural(b), kit::plural(o)),
                };
                let color = if bad > 0 { style::error(ui.visuals()) } else if other > 0 { style::amber(ui.visuals()) } else { style::ok(ui.visuals()) };
                let r = ui.add(egui::Button::new(RichText::new(text).color(color)).frame(false));
                let (rect, _) = ui.allocate_exact_size(egui::vec2(10., 16.), egui::Sense::hover());
                widgets::lamp(ui.painter(), rect.center(), Some(color), color);
                if r.clicked() {
                    self.view = View::Alarms;
                }
            });
        });
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.;
            widgets::caption(ui, "Overview");
            let open = self.alarms.open().iter().filter(|a| !a.acknowledged).count();
            for (v, icon, t, badge) in [(View::Dashboard, Icon::Grid, "Dashboard", 0), (View::Alarms, Icon::Info, "Alarms", open), (View::Activity, Icon::List, "Activity", 0)] {
                if kit::nav_row(ui, icon, t, 0., self.view == v, badge).clicked() {
                    self.view = v;
                }
            }
            ui.add_space(8.);
            widgets::caption(ui, "Servers");
            let mut toggle = None;
            let mut go = None;
            for (i, m) in self.servers.iter().enumerate() {
                let worst = self.alarms.worst(&m.conn.label);
                let lamp = kit::server_lamp(ui.visuals(), &m.conn.link(), worst);
                let here = matches!(self.view, View::Server(j, _) if j == i);
                let r = kit::tree_row(ui, m.expanded, lamp, &m.conn.label, here && !m.expanded);
                if r.toggled {
                    toggle = Some(i);
                }
                if r.clicked {
                    go = Some(View::Server(i, Page::Overview));
                    if !m.expanded {
                        toggle = Some(i);
                    }
                }
                r.response.context_menu(|ui| {
                    if ui.button("Edit Server…").clicked() {
                        go = Some(View::Server(i, Page::Overview));
                        toggle = None;
                        self.add = Some(AddServer { label: m.conn.label.clone(), address: m.conn.endpoint.address.clone(), token: self.settings.servers.iter().find(|s| s.label == m.conn.label).map(|s| s.token.clone()).unwrap_or_default(), error: None, editing: Some(i) });
                    }
                    if ui.button("Remove Server…").clicked() {
                        self.confirm = Some(Confirm::forget(&m.conn.label));
                    }
                });
                if m.expanded {
                    for p in Page::ALL {
                        if p.hidden(&m.conn) {
                            continue;
                        }
                        let sel = self.view == View::Server(i, p);
                        if kit::nav_row(ui, p.icon(), p.label(), 18., sel, 0).clicked() {
                            go = Some(View::Server(i, p));
                        }
                    }
                }
            }
            if self.servers.is_empty() {
                widgets::hint(ui, "No servers yet.");
            }
            if let Some(i) = toggle {
                if let Some(m) = self.servers.get_mut(i) {
                    m.expanded = !m.expanded;
                }
            }
            if let Some(v) = go {
                self.view = v;
            }
            ui.add_space(8.);
            widgets::caption(ui, "Tools");
            for (v, icon, t) in [(View::Console, Icon::Wrench, "API Console"), (View::Preferences, Icon::Gear, "Preferences")] {
                if kit::nav_row(ui, icon, t, 0., self.view == v, 0).clicked() {
                    self.view = v;
                }
            }
        });
    }

    fn status_bar(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let online = self.servers.iter().filter(|m| m.conn.link() == Link::Online).count();
            let total = self.servers.len();
            widgets::dot(ui, online == total && total > 0);
            widgets::quiet(ui, RichText::new(format!("{online} of {total} server{} online", kit::plural(total))).small());
            if let View::Server(i, _) = self.view {
                if let Some(m) = self.servers.get(i) {
                    ui.add_space(12.);
                    let who = m.conn.snapshot().and_then(|s| s.whoami.clone()).map(|w| format!(" · signed in as {} ({} access)", w.name, w.scope.name())).unwrap_or_default();
                    widgets::quiet(ui, RichText::new(format!("{} at {}{who}", m.conn.label, m.conn.endpoint.address)).small());
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let busy: usize = self.servers.iter().map(|m| m.conn.busy()).sum();
                if busy > 0 {
                    widgets::quiet(ui, RichText::new(format!("{busy} call{} running", kit::plural(busy))).small());
                    ui.add_space(12.);
                }
                let newest = self.servers.iter().filter_map(|m| m.conn.polled()).min();
                if let Some(d) = newest {
                    widgets::quiet(ui, RichText::new(format!("Updated {} ago", kit::duration(i64::try_from(d.as_secs()).unwrap_or(0)))).small());
                }
            });
        });
    }

    fn page(&mut self, ui: &mut egui::Ui) {
        match self.view {
            View::Dashboard => pages::dashboard::show(ui, &mut self.servers, &self.alarms, &mut self.global, &mut self.view),
            View::Alarms => {
                let before = self.settings.rules;
                pages::alarms::show(ui, &mut self.alarms, &mut self.settings.rules, &mut self.global);
                if self.settings.rules != before {
                    self.save();
                }
            }
            View::Activity => pages::activity::show(ui, &self.servers, &mut self.global),
            View::Console => pages::console::show(ui, &mut self.servers, &mut self.global),
            View::Preferences => {
                let own_look = self.bar != menu::Bar::Embedded;
                if pages::preferences::show(ui, &mut self.settings, self.path.as_deref(), own_look) {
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
                if m.conn.link() == Link::NotSetUp {
                    if let Some(g) = pages::genesis::show(ui, &mut m.conn, &mut m.pages.genesis) {
                        self.set_up(i, &g);
                    }
                    return;
                }
                let Some(snap) = m.conn.snapshot() else {
                    pages::waiting(ui, &m.conn);
                    return;
                };
                let mut here = Here::new(&mut m.conn, snap, &mut self.pending, &mut self.confirm);
                pages::show(ui, page, &mut here, &mut m.pages);
                if let Some(v) = here.go.take() {
                    self.view = View::Server(i, v);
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
        self.palette_dialog(ctx);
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
            let id = m.conn.ask(&method, params, fleet::Purpose::Change);
            self.pending.push(Pending { server: c.server.clone(), id, label: c.done.clone() });
        }
    }

    fn add_dialog(&mut self, ctx: &egui::Context) {
        let Some(a) = &mut self.add else { return };
        let mut open = true;
        let mut decision = None;
        let title = if a.editing.is_some() { "Edit Server" } else { "Add Server" };
        widgets::dialog(title, &mut open).default_width(420.).show(ctx, |ui| {
            widgets::hint(ui, "The server's address and a token for it. Make a token at the server's Executive with Add Management Token. For a new server, use the setup token it shows when it starts, and the manager will help you set it up.");
            ui.add_space(8.);
            widgets::form(ui, "add-server", |ui| {
                widgets::row(ui, "Name", |ui| ui.add(widgets::text_edit(&mut a.label).hint_text("as the manager shows it").desired_width(260.)));
                widgets::row(ui, "Address", |ui| ui.add(widgets::text_edit(&mut a.address).hint_text("localhost:3335").desired_width(260.)));
                widgets::row(ui, "Token", |ui| ui.add(widgets::text_edit(&mut a.token).password(true).hint_text("drongo-…").desired_width(260.)));
            });
            if let Some(e) = &a.error {
                widgets::warning(ui, e);
            }
            ui.add_space(8.);
            let ok = !a.address.trim().is_empty() && !a.token.trim().is_empty();
            decision = widgets::dialog_buttons(ui, if a.editing.is_some() { "Save" } else { "Add" }, ok, false);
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
            a.error = Some("The address is host:port, like localhost:3335.".into());
            return;
        }
        let label = if a.label.trim().is_empty() { address.clone() } else { a.label.trim().to_string() };
        let editing = a.editing;
        let taken = self.servers.iter().enumerate().any(|(i, m)| m.conn.label.eq_ignore_ascii_case(&label) && Some(i) != editing);
        if taken {
            a.error = Some(format!("A server is already called {label}."));
            return;
        }
        let s = SavedServer { label, address, token: a.token.trim().to_string() };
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

    fn palette_dialog(&mut self, ctx: &egui::Context) {
        let Some(p) = &mut self.palette else { return };
        let entries = pages::palette_entries(&self.servers);
        let q = p.query.to_lowercase();
        let hits: Vec<&pages::Entry> = entries.iter().filter(|e| q.split_whitespace().all(|w| e.text.to_lowercase().contains(w))).take(12).collect();
        let mut close = false;
        let mut chosen = None;
        egui::Area::new(egui::Id::unique("drongo-manager-palette")).anchor(egui::Align2::CENTER_TOP, [0., 90.]).order(egui::Order::Foreground).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                ui.set_width(520.);
                let r = ui.add(widgets::text_edit(&mut p.query).hint_text("Go to a page, server, user, printer, drawer…").desired_width(f32::INFINITY));
                r.request_focus();
                if r.changed() {
                    p.chosen = 0;
                }
                let (down, up, enter, esc) = ui.input(|i| (i.key_pressed(egui::Key::ArrowDown), i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
                if down {
                    p.chosen = (p.chosen + 1).min(hits.len().saturating_sub(1));
                }
                if up {
                    p.chosen = p.chosen.saturating_sub(1);
                }
                if esc {
                    close = true;
                }
                ui.add_space(4.);
                for (n, e) in hits.iter().enumerate() {
                    let sel = n == p.chosen;
                    let r = ui.add(egui::Button::selectable(sel, format!("{}   ", e.text)).min_size(egui::vec2(ui.available_width(), 24.)));
                    if r.clicked() || (enter && sel) {
                        chosen = Some(e.view);
                    }
                }
                if hits.is_empty() {
                    widgets::hint(ui, "Nothing matches.");
                }
            });
        });
        if let Some(v) = chosen {
            self.view = v;
            close = true;
        }
        if close {
            self.palette = None;
        }
    }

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
        let ctx = root.ctx().clone();
        menu::edit_events(&ctx);
        self.collect();
        self.menus(root);
        egui::Panel::top("toolbar").frame(egui::Frame::side_top_panel(&ctx.global_style()).inner_margin(egui::Margin::symmetric(8, 6))).show(root, |ui| self.toolbar(ui));
        egui::Panel::bottom("status").frame(egui::Frame::side_top_panel(&ctx.global_style()).inner_margin(egui::Margin::symmetric(10, 3))).show(root, |ui| self.status_bar(ui));
        egui::Panel::left("inventory").resizable(true).default_size(230.).size_range(180.0..=360.).frame(egui::Frame::side_top_panel(&ctx.global_style()).inner_margin(egui::Margin::same(8))).show(root, |ui| self.sidebar(ui));
        // The page's own scroll areas leave room for their bars (`widgets::page`).
        let frame = style::page_frame(&ctx.global_style()).inner_margin(egui::Margin::same(style::SECTION as i8));
        egui::CentralPanel::default().frame(frame).show(root, |ui| self.page(ui));
        self.dialogs(&ctx);
        self.about_window(&ctx);
        kit::toasts(&ctx, &mut self.toasts);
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
}
