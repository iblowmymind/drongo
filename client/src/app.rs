//! The window: the log on page until someone is logged on, then the pages.

use crate::art::{Gallery, Sent};
use crate::link::{Ask, BrandPicture, Call, Link, Problem, Wire};
use crate::model::{Jobs, Light, Me, Preferences, Printer, Service, Summary};
use crate::theme::{self, Brand, Look, Theme};
use crate::transfers::Transfers;
use crate::ui::{self, Page};
use drongo_manager::host;
use drongo_manager::saved::Appearance;
use drongo_manager::ui::kit::{self, Toast, ToastKind};
use drongo_manager::ui::style;
use eframe::egui;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Makes the connection to a server's address.
pub type Connect = Box<dyn Fn(&egui::Context, &str) -> Box<dyn Wire>>;

/// How long the lists of mail and of printing are shown before they are
/// asked for again, in seconds; those of printing while something prints.
const LISTS: f64 = 20.;
const PRINTING: f64 = 3.;
/// How soon a service that was switched on or off is noticed.
const SERVICES: f64 = 10.;

/// What the program starts with.
pub struct Launch {
    pub connect: Connect,
    pub address: String,
    pub server: Server,
}

/// Who says which server.
pub enum Server {
    /// A page is a server's already.
    Fixed,
    /// The person, at log on; the last one is kept in this file.
    Asked { kept: Option<PathBuf> },
}

/// The server logged on to last.
pub fn kept_address(file: &Path) -> Option<String> {
    let text = String::from_utf8(host::kept(file).ok()??).ok()?;
    Some(text.trim().to_string()).filter(|t| !t.is_empty())
}

/// The program's name, on its window.
pub fn title() -> String {
    crate::words::install();
    t!("app-client")
}

#[cfg(not(target_family = "wasm"))]
pub fn viewport() -> egui::ViewportBuilder {
    // On macOS the app bundle's own icon stands.
    #[cfg(target_os = "macos")]
    let icon = egui::IconData::default();
    #[cfg(not(target_os = "macos"))]
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("ui/icon-256.png")).unwrap_or_default();
    egui::ViewportBuilder::default().with_app_id("drongo-client").with_title(title()).with_inner_size([1280., 800.]).with_min_inner_size([360., 480.]).with_icon(icon)
}

impl Launch {
    /// The address for the log on page to ask for.
    fn asked(&self) -> Option<String> {
        match self.server {
            Server::Fixed => None,
            Server::Asked { .. } => Some(self.address.clone()),
        }
    }
}

/// What several pages show.
#[derive(Default)]
pub struct Feeds {
    pub inbox: Ask<Vec<Summary>>,
    pub jobs: Ask<Jobs>,
    pub printers: Ask<Vec<Printer>>,
}

impl Feeds {
    fn fresh(&mut self, link: &mut Link, services: &[Service]) {
        if services.contains(&Service::Mail) {
            self.inbox.fresh(link, LISTS, "mail.inbox", || Value::Null);
        }
        if services.contains(&Service::Print) {
            let printing = self.jobs.ok().is_some_and(|j| !j.queue.is_empty());
            self.jobs.fresh(link, if printing { PRINTING } else { LISTS }, "print.documents", || Value::Null);
            self.printers.fresh(link, 60., "print.printers", || Value::Null);
        }
    }

    pub fn new_mail(&self) -> usize {
        self.inbox.ok().map_or(0, |l| l.iter().filter(|s| s.new).count())
    }
}

/// Someone at work.
pub struct Session {
    /// As the server last said: it stays while the server can't be reached.
    pub me: Me,
    asked: Ask<Me>,
    prefs: Ask<Option<Preferences>>,
    /// As set now, and as the server has them.
    pub set: Preferences,
    saved: Preferences,
    saving: Ask<Value>,
    pub feeds: Feeds,
    pub transfers: Transfers,
    pub page: Page,
    pub pages: ui::Pages,
}

impl Session {
    fn new(link: &mut Link, me: Me) -> Session {
        let mut prefs = Ask::default();
        prefs.method(link, "preferences.get", Value::Null);
        Session { me, asked: Ask::default(), prefs, set: Preferences::default(), saved: Preferences::default(), saving: Ask::default(), feeds: Feeds::default(), transfers: Transfers::default(), page: Page::kept(&host::shown()), pages: ui::Pages::default() }
    }

    /// What `Page::kept` finds the page again by.
    fn kept(&self) -> &'static str {
        let page = if let Page::Document(_) = &self.page { self.pages.opened_on() } else { &self.page };
        page.slug()
    }

    fn follow(&mut self, link: &mut Link) {
        if self.asked.fresh(link, SERVICES, "me", || Value::Null) {
            if let Some(me) = self.asked.ok() {
                self.me = me.clone();
            }
        }
        if !self.page.offered(&self.me.services) {
            self.page = Page::Home;
        }
        if self.prefs.poll(link) {
            if let Some(p) = self.prefs.ok().and_then(Clone::clone) {
                self.saved = p.clone();
                self.set = p;
            }
        }
        self.saving.poll(link);
        // Not before what was kept is here, or it would be written over.
        if self.prefs.ok().is_some() && self.set != self.saved && !self.saving.waiting() {
            if let Ok(v) = serde_json::to_value(&self.set) {
                self.saving.method(link, "preferences.set", v);
                self.saved = self.set.clone();
            }
        }
        self.feeds.fresh(link, &self.me.services);
        self.transfers.work(link);
    }
}

enum Phase {
    /// The server is asked who is logged on: after a log on, or for a
    /// browser that may be already.
    Asking(Ask<Me>),
    LogOn(ui::logon::State),
    In(Box<Session>),
}

impl Phase {
    fn asking(link: &mut Link) -> Phase {
        let mut me = Ask::default();
        me.method(link, "me", Value::Null);
        Phase::Asking(me)
    }
}

pub struct App {
    launch: Launch,
    link: Link,
    brand: Ask<Brand>,
    gallery: Gallery,
    phase: Phase,
    /// The colors the controls have now.
    tinted: Theme,
    toasts: Vec<Toast>,
    /// The server did not answer, and the person was told.
    told_down: bool,
}

impl App {
    pub fn new(ctx: &egui::Context, launch: Launch) -> App {
        crate::words::install();
        style::install(ctx);
        let mut link = Link::new((launch.connect)(ctx, &launch.address));
        // A program's log on ends with it; a browser keeps the last.
        let phase = match launch.server {
            Server::Fixed => {
                Phase::asking(&mut link)
            }
            Server::Asked { .. } => Phase::LogOn(ui::logon::State::new(launch.asked())),
        };
        App { launch, link, brand: Ask::default(), gallery: Gallery::default(), phase, tinted: Theme::Default, toasts: Vec::new(), told_down: false }
    }

    /// The page shown.
    pub fn page(&self) -> Option<&Page> {
        match &self.phase {
            Phase::Asking(_) | Phase::LogOn(_) => None,
            Phase::In(s) => Some(&s.page),
        }
    }

    /// Whether nothing is on its way.
    pub fn settled(&self) -> bool {
        let moving = match &self.phase {
            Phase::Asking(_) | Phase::LogOn(_) => false,
            Phase::In(s) => s.transfers.busy(),
        };
        !self.link.busy() && !moving
    }

    /// Draw the window in `root` and handle what happened since the last
    /// frame.
    pub fn show(&mut self, root: &mut egui::Ui) {
        let ctx = root.ctx().clone();
        kit::part_fields(&ctx);
        self.link.collect(ctx.input(|i| i.time));
        self.gallery.collect(&ctx, &mut self.link);
        self.brand.poll(&mut self.link);
        if self.brand.value.is_none() && !self.brand.waiting() {
            self.brand.send(&mut self.link, Call::Appearance);
        }
        let brand = self.brand.ok().cloned().unwrap_or_default();
        if brand.theme != self.tinted {
            self.tinted = brand.theme;
            style::tint(&ctx, theme::tints(brand.theme));
        }
        let look = Look::new(brand.theme, root.visuals());
        for (which, stamp) in [(BrandPicture::Logo, &brand.logo), (BrandPicture::Background, &brand.background)] {
            if let Some(stamp) = stamp {
                self.gallery.get(&mut self.link, &Sent::Brand(which, stamp.clone()));
            }
        }
        if std::mem::take(&mut self.link.ended) {
            if let Phase::In(s) = &self.phase {
                let name = s.me.name.clone();
                self.phase = Phase::LogOn(ui::logon::State::ended(self.launch.asked(), name));
                self.gallery = Gallery::default();
            }
        }
        if let Phase::Asking(me) = &mut self.phase {
            if me.poll(&mut self.link) {
                self.phase = match me.ok().cloned() {
                    Some(me) => Phase::In(Box::new(Session::new(&mut self.link, me))),
                    None => Phase::LogOn(ui::logon::State::new(self.launch.asked())),
                };
            }
        }
        match &mut self.phase {
            Phase::Asking(_) => ui::logon::waiting(root, &mut self.link, &mut self.gallery, &look, &brand),
            Phase::LogOn(state) => match ui::logon::show(root, &mut self.link, &mut self.gallery, &look, &brand, state) {
                Some(ui::logon::Did::LoggedOn) => {
                    if let Server::Asked { kept: Some(file) } = &self.launch.server {
                        if let Err(e) = host::keep(file, self.launch.address.as_bytes()) {
                            self.toasts.push(Toast::new(ToastKind::Error, t!("app-not-kept", why = e.to_string())));
                        }
                    }
                    self.phase = Phase::asking(&mut self.link);
                    self.brand = Ask::default();
                }
                Some(ui::logon::Did::Server(address)) => {
                    self.link = Link::new((self.launch.connect)(&ctx, &address));
                    self.launch.address = address;
                    self.brand = Ask::default();
                    self.gallery = Gallery::default();
                }
                None => {}
            },
            Phase::In(s) => {
                s.follow(&mut self.link);
                let light = match s.set.light {
                    Light::System => Appearance::System,
                    Light::Light => Appearance::Light,
                    Light::Dark => Appearance::Dark,
                };
                style::set_appearance(&ctx, light);
                let off = ui::show(root, &mut self.link, &mut self.gallery, &mut self.toasts, &look, &brand, s);
                host::show(if off { "" } else { s.kept() });
                if off {
                    Ask::<Value>::default().send(&mut self.link, Call::LogOff);
                    self.phase = Phase::LogOn(ui::logon::State::new(self.launch.asked()));
                    self.gallery = Gallery::default();
                }
            }
        }
        if self.link.down && !self.told_down {
            self.toasts.push(Toast::new(ToastKind::Error, Problem::Unreachable.words()));
        }
        self.told_down = self.link.down;
        kit::toasts(&ctx, &mut self.toasts);
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
    }
}

impl eframe::App for App {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(root);
    }
}
