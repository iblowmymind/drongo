//! The manager's window: a menu bar and toolbar, the inventory of
//! servers down the left, the chosen page in the middle and a status bar
//! at the foot.  Pages live in `pages`; what they share in `kit`.

pub mod autoprint;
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
    let viewport = egui::ViewportBuilder::default().with_title(t!("app-title")).with_inner_size([1280.0, 800.0]).with_min_inner_size([900.0, 560.0]);
    #[cfg(target_os = "macos")]
    let viewport = viewport.with_icon(egui::IconData::default());
    #[cfg(not(target_os = "macos"))]
    let viewport = viewport.with_icon(eframe::icon_data::from_png_bytes(include_bytes!("icon-256.png")).unwrap_or_default());
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(&t!("app-title"), options, Box::new(move |cc| Ok(Box::new(App::new(&cc.egui_ctx, launch))))).map_err(|e| t!("app-no-window", error = e.to_string()))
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
    /// Its printers' documents, printed here as their default action says.
    pub autoprint: autoprint::AutoPrint,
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
        kit::set_column_widths(ctx, app.settings.column_widths.clone());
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
                toasts.push(Toast::new(ToastKind::Error, t!("app-settings-unreadable", error = e)));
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
        self.servers.push(Managed { conn, pages: pages::ServerPages::default(), expanded: self.servers.is_empty(), autoprint: autoprint::AutoPrint::default() });
    }

    fn save(&mut self) {
        let Some(p) = self.path.clone() else {
            self.toast(ToastKind::Error, t!("app-settings-no-home"));
            return;
        };
        if let Err(e) = saved::save(&p, &self.settings) {
            self.toast(ToastKind::Error, t!("app-settings-not-saved", error = e.to_string()));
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
                Ok(_) => self.toast(ToastKind::Done, t!("app-change-done", server = server, change = label)),
                Err(e) => self.toast(ToastKind::Error, t!("app-change-failed", server = server, change = label, error = e.to_string())),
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
                self.toasts.push(Toast::new(kind, t!("app-change-done", server = label, change = text)));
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
        let network = kit::xerox_number(u64::from(g.network));
        let note = if kept { t!("app-set-up-kept", server = label, name = g.server, network = network) } else { t!("app-set-up-this-run", server = label, name = g.server, network = network) };
        self.toast(ToastKind::Done, note);
    }

    fn remove_server(&mut self, i: usize) {
        if i < self.servers.len() {
            let m = self.servers.remove(i);
            self.alarms.forget(&m.conn.label);
            self.settings.servers.retain(|s| s.label != m.conn.label);
            self.save();
            self.view = View::Dashboard;
            self.toast(ToastKind::Done, t!("app-removed-server", server = m.conn.label));
        }
    }

    /// What the menus need to know.
    fn menu_state(&self) -> menu::MenuState {
        menu::MenuState { server: matches!(self.view, View::Server(..)), bar: self.bar, locale: crate::i18n::current() }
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
            M::Page(p) => {
                if let Some(i) = current {
                    self.view = View::Server(i, p);
                }
            }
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
        widgets::dialog(&t!("app-about-title"), &mut open).show(ctx, |ui| {
            ui.label(widgets::strong(ui, t!("app-about-version", version = env!("DRONGO_VERSION"))));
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
            if widgets::icon_text_button(ui, Icon::Plus, &t!("app-add-server"), false, false).clicked() {
                self.add = Some(AddServer::default());
            }
            if widgets::icon_text_button(ui, Icon::Refresh, &t!("app-refresh"), false, false).on_hover_text(t!("app-refresh-hint")).clicked() {
                self.refresh();
            }
            if widgets::search_field(ui, &t!("app-search"), 300.).clicked() {
                self.palette = Some(Palette::default());
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let counts = self.alarms.counts();
                let bad = counts.get(&Severity::Critical).copied().unwrap_or(0) + counts.get(&Severity::Major).copied().unwrap_or(0);
                let other = counts.get(&Severity::Minor).copied().unwrap_or(0) + counts.get(&Severity::Warning).copied().unwrap_or(0);
                let text = t!("app-alarm-count", alarms = bad, warnings = other);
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
            widgets::caption(ui, &t!("app-sidebar-overview"));
            let open = self.alarms.open().iter().filter(|a| !a.acknowledged).count();
            for (v, icon, t, badge) in [(View::Dashboard, Icon::Grid, t!("app-dashboard"), 0), (View::Alarms, Icon::Info, t!("app-alarms"), open), (View::Activity, Icon::List, t!("app-activity"), 0)] {
                if kit::nav_row(ui, icon, &t, 0., self.view == v, badge).clicked() {
                    self.view = v;
                }
            }
            ui.add_space(8.);
            widgets::caption(ui, &t!("app-sidebar-servers"));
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
                    if ui.button(t!("app-edit-server")).clicked() {
                        go = Some(View::Server(i, Page::Overview));
                        toggle = None;
                        self.add = Some(AddServer { label: m.conn.label.clone(), address: m.conn.endpoint.address.clone(), token: self.settings.servers.iter().find(|s| s.label == m.conn.label).map(|s| s.token.clone()).unwrap_or_default(), error: None, editing: Some(i) });
                    }
                    if ui.button(t!("app-remove-server")).clicked() {
                        self.confirm = Some(Confirm::forget(&m.conn.label));
                    }
                });
                if m.expanded {
                    for p in Page::ALL {
                        if p.hidden(&m.conn) {
                            continue;
                        }
                        let sel = self.view == View::Server(i, p);
                        if kit::nav_row(ui, p.icon(), &p.label(), 18., sel, 0).clicked() {
                            go = Some(View::Server(i, p));
                        }
                    }
                }
            }
            if self.servers.is_empty() {
                widgets::hint(ui, &t!("app-no-servers"));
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
            widgets::caption(ui, &t!("app-sidebar-tools"));
            for (v, icon, t) in [(View::Console, Icon::Wrench, t!("app-api-console")), (View::Preferences, Icon::Gear, t!("app-preferences"))] {
                if kit::nav_row(ui, icon, &t, 0., self.view == v, 0).clicked() {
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
            widgets::quiet(ui, RichText::new(t!("app-servers-online", online = online, total = total)).small());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let busy: usize = self.servers.iter().map(|m| m.conn.busy()).sum();
                if busy > 0 {
                    widgets::quiet(ui, RichText::new(t!("app-calls-running", count = busy)).small());
                    ui.add_space(12.);
                }
                let newest = self.servers.iter().filter_map(|m| m.conn.polled()).min();
                if let Some(d) = newest {
                    widgets::quiet(ui, RichText::new(t!("app-updated-ago", span = kit::duration(i64::try_from(d.as_secs()).unwrap_or(0)))).small());
                }
            });
        });
    }

    fn page(&mut self, ui: &mut egui::Ui) {
        match self.view {
            View::Dashboard => pages::dashboard::show(ui, &mut self.servers, &self.alarms, &mut self.global, &mut self.view),
            View::Alarms => {
                pages::alarms::show(ui, &mut self.alarms, &mut self.global);
            }
            View::Activity => pages::activity::show(ui, &self.servers, &mut self.global),
            View::Console => pages::console::show(ui, &mut self.servers, &mut self.global),
            View::Preferences => {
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
                if m.conn.link() == Link::NotSetUp {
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
                let mut here = Here::new(&mut m.conn, snap, &mut self.pending, &mut self.confirm, actions);
                pages::show(ui, page, &mut here, &mut m.pages);
                let go = here.go.take();
                let changed = *here.printer_actions != before;
                if let Some(v) = go {
                    self.view = View::Server(i, v);
                }
                if changed {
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
        let title = if a.editing.is_some() { t!("app-edit-server-title") } else { t!("app-add-server-title") };
        widgets::dialog(&title, &mut open).default_width(420.).show(ctx, |ui| {
            widgets::form(ui, "add-server", |ui| {
                widgets::row(ui, &t!("app-server-name"), |ui| ui.add(widgets::text_edit(&mut a.label).desired_width(260.)));
                widgets::row(ui, &t!("app-server-address"), |ui| ui.add(widgets::text_edit(&mut a.address).hint_text("localhost:3335").desired_width(260.)));
                widgets::row(ui, &t!("app-server-token"), |ui| ui.add(widgets::text_edit(&mut a.token).password(true).hint_text("drongo-…").desired_width(260.)));
            });
            if let Some(e) = &a.error {
                widgets::warning(ui, e);
            }
            ui.add_space(8.);
            let ok = !a.address.trim().is_empty() && !a.token.trim().is_empty();
            decision = widgets::dialog_buttons(ui, &if a.editing.is_some() { t!("app-save") } else { t!("app-add") }, ok, false);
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
            a.error = Some(t!("app-bad-address"));
            return;
        }
        let label = if a.label.trim().is_empty() { address.clone() } else { a.label.trim().to_string() };
        let editing = a.editing;
        let taken = self.servers.iter().enumerate().any(|(i, m)| m.conn.label.eq_ignore_ascii_case(&label) && Some(i) != editing);
        if taken {
            a.error = Some(t!("app-server-name-taken", server = label));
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
        // The rest of the window darkens behind the palette, and a click
        // there closes it.
        let screen = ctx.content_rect();
        let shade = egui::Area::new(egui::Id::unique("drongo-manager-palette-shade")).fixed_pos(screen.min).order(egui::Order::Middle).show(ctx, |ui| {
            let r = ui.allocate_rect(screen, egui::Sense::click());
            ui.painter().rect_filled(screen, 0., egui::Color32::from_black_alpha(110));
            r
        });
        if shade.inner.clicked() {
            close = true;
        }
        egui::Area::new(egui::Id::unique("drongo-manager-palette")).anchor(egui::Align2::CENTER_TOP, [0., 90.]).order(egui::Order::Foreground).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                ui.set_width(520.);
                let r = ui.add(widgets::text_edit(&mut p.query).hint_text(t!("app-search")).desired_width(f32::INFINITY));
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
                    widgets::hint(ui, &t!("app-nothing-matches"));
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
