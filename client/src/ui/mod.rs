//! The pages, and what surrounds them.

pub mod compose;
pub mod desktop;
pub mod document;
pub mod files;
pub mod home;
pub mod logon;
pub mod mail;
mod paint;
pub mod print;
pub mod settings;

use crate::app::{Feeds, Session};
use crate::art::{self, Gallery, Sent, Shown};
use crate::link::{BrandPicture, Link};
use crate::model::{Entry, Me, Place, Preferences, Recent, Service};
use crate::transfers::{Transfers, What};
use crate::theme::{Brand, Look};
use drongo_manager::host;
use drongo_manager::ui::icons::{self, Icon};
use drongo_manager::ui::kit::{Toast, ToastKind};
use drongo_manager::ui::{style, widgets};
pub use drongo_manager::ui::narrow;
use eframe::egui::{self, Align, Color32, Layout, Rect, Sense};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Page {
    Home,
    Files,
    Mail,
    Print,
    Desktop,
    Settings,
    Document(document::Subject),
}

/// The pages that have a place of their own at the top and on the home
/// page, in this order.
const APPS: [(Page, art::App, Icon); 4] = [
    (Page::Files, art::App::Files, Icon::Folder),
    (Page::Mail, art::App::Mail, Icon::Mail),
    (Page::Print, art::App::Print, Icon::Printer),
    (Page::Desktop, art::App::Desktop, Icon::Desktop),
];

impl Page {
    /// The page of a browser's address, by its `slug`.
    pub fn kept(slug: &str) -> Page {
        let all = [Page::Files, Page::Mail, Page::Print, Page::Desktop, Page::Settings];
        all.into_iter().find(|p| p.slug() == slug).unwrap_or(Page::Home)
    }

    /// Its name in the address, none for one that is not kept.
    pub fn slug(&self) -> &'static str {
        match self {
            Page::Files => "files",
            Page::Mail => "mail",
            Page::Print => "print",
            Page::Desktop => "desktop",
            Page::Settings => "settings",
            Page::Home | Page::Document(_) => "",
        }
    }

    /// The service it is a page of.
    fn service(&self) -> Option<Service> {
        match self {
            Page::Files | Page::Desktop => Some(Service::File),
            Page::Mail => Some(Service::Mail),
            Page::Print => Some(Service::Print),
            Page::Document(subject) => Some(match subject.what {
                What::File(_) => Service::File,
                What::Attached { .. } => Service::Mail,
                What::Printed(_) => Service::Print,
            }),
            Page::Home | Page::Settings => None,
        }
    }

    /// Whether it is there on a server with these services.
    pub fn offered(&self, services: &[Service]) -> bool {
        self.service().is_none_or(|s| services.contains(&s))
    }

    pub fn name(&self) -> String {
        match self {
            Page::Home => t!("page-home"),
            Page::Files => t!("page-files"),
            Page::Mail => t!("page-mail"),
            Page::Print => t!("page-print"),
            Page::Desktop => t!("page-desktop"),
            Page::Settings => t!("page-settings"),
            Page::Document(_) => t!("page-document"),
        }
    }

    /// Under an icon on a phone.
    fn short(&self) -> String {
        match self {
            Page::Home => t!("page-home"),
            Page::Files => t!("page-files-short"),
            Page::Mail => t!("page-mail-short"),
            Page::Print => t!("page-print-short"),
            Page::Desktop => t!("page-desktop"),
            Page::Settings => t!("page-settings"),
            Page::Document(_) => t!("page-document"),
        }
    }
}

/// The pages' own state.
#[derive(Default)]
pub struct Pages {
    files: files::State,
    mail: mail::State,
    print: print::State,
    desktop: desktop::State,
    document: document::State,
}

impl Pages {
    /// The page the document shown was opened on.
    pub fn opened_on(&self) -> &Page {
        &self.document.from
    }
}

/// What a page works with.
pub struct Here<'a> {
    pub link: &'a mut Link,
    pub gallery: &'a mut Gallery,
    pub toasts: &'a mut Vec<Toast>,
    pub look: &'a Look,
    pub me: Me,
    pub set: &'a mut Preferences,
    pub feeds: &'a mut Feeds,
    pub transfers: &'a mut Transfers,
    /// Where to go next.
    pub go: Option<Page>,
    /// The document gone to is to be printed.
    pub print: bool,
    /// What the page says in the bar at the bottom, some in a color.
    pub status: Vec<(String, Option<Color32>)>,
}

impl Here<'_> {
    pub fn has(&self, service: Service) -> bool {
        self.me.services.contains(&service)
    }

    /// The pages of `APPS` this server has.
    fn apps(&self) -> impl Iterator<Item = &'static (Page, art::App, Icon)> + use<> {
        let services = self.me.services.clone();
        APPS.iter().filter(move |(p, _, _)| p.offered(&services))
    }

    /// Show a document, and remember it.
    pub fn open(&mut self, place: Place, e: &Entry) {
        let opened = host::SystemTime::now().duration_since(host::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
        self.set.opened(Recent { place: place.clone(), name: e.name.clone(), file_type: e.file_type, opened });
        self.go = Some(Page::Document(document::file(place, e)));
    }

    pub fn done(&mut self, text: String) {
        self.toasts.push(Toast::new(ToastKind::Done, text));
    }

    pub fn failed(&mut self, text: String) {
        self.toasts.push(Toast::new(ToastKind::Error, text));
    }
}

/// Draw the pages; true to log off.
pub fn show(root: &mut egui::Ui, link: &mut Link, gallery: &mut Gallery, toasts: &mut Vec<Toast>, look: &Look, brand: &Brand, s: &mut Session) -> bool {
    let ctx = root.ctx().clone();
    let phone = narrow(&ctx);
    let mut here = Here { link, gallery, toasts, look, me: s.me.clone(), set: &mut s.set, feeds: &mut s.feeds, transfers: &mut s.transfers, go: None, print: false, status: Vec::new() };
    let bar = egui::Frame::new().fill(look.bar);
    let off = egui::Panel::top("top").exact_size(if phone { 52. } else { 37. }).frame(bar).show_separator_line(false).show(root, |ui| top(ui, &mut here, brand, &s.page, &s.pages.document.from)).inner;
    let page = egui::Frame::new().fill(style::page_fill(root.visuals()));
    let foot = (s.page != Page::Home).then(|| {
        let chrome = egui::Frame::new().fill(style::chrome_fill(root.visuals()));
        egui::Panel::bottom("status").exact_size(if phone { 34. } else { 24. }).frame(chrome).show_separator_line(false).show(root, |ui| ui.max_rect()).inner
    });
    // The File Manager lists them itself.
    let news = std::mem::take(&mut here.transfers.news);
    if s.page != Page::Files {
        for n in news {
            match n {
                Ok(text) => here.done(text),
                Err(text) => here.failed(text),
            }
        }
    }
    egui::CentralPanel::default().frame(page).show(root, |ui| {
        ui.spacing_mut().item_spacing.y = 0.;
        match &s.page {
            Page::Home => home::show(ui, &mut here, brand),
            Page::Files => files::show(ui, &mut here, &mut s.pages.files),
            Page::Mail => mail::show(ui, &mut here, &mut s.pages.mail),
            Page::Print => print::show(ui, &mut here, &mut s.pages.print),
            Page::Desktop => desktop::show(ui, &mut here, &mut s.pages.desktop),
            Page::Settings => settings::show(ui, &mut here),
            Page::Document(subject) => document::show(ui, &mut here, &mut s.pages.document, subject),
        }
    });
    if let Some(rect) = foot {
        let (status, server) = (std::mem::take(&mut here.status), here.me.server.clone());
        root.painter().hline(rect.x_range(), rect.top() + 0.5, style::line(root.visuals()));
        let mut row = root.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(egui::vec2(12., 0.))).layout(Layout::left_to_right(Align::Center)));
        row.spacing_mut().item_spacing.x = 18.;
        for (t, color) in &status {
            let color = color.unwrap_or(style::secondary(root.visuals()));
            row.add(egui::Label::new(egui::RichText::new(t).color(color)));
        }
        if !phone {
            row.with_layout(Layout::right_to_left(Align::Center), |ui| widgets::quiet(ui, server));
        }
    }
    if let Some(to) = here.go.take() {
        if matches!(to, Page::Document(_)) && !matches!(s.page, Page::Document(_)) {
            s.pages.document.from = s.page.clone();
        }
        s.page = to;
        ctx.request_repaint();
    }
    off
}

/// The bar at the top; true to log off.
fn top(ui: &mut egui::Ui, here: &mut Here, brand: &Brand, page: &Page, from: &Page) -> bool {
    let phone = narrow(ui.ctx());
    let look = here.look;
    let rect = ui.max_rect();
    ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, egui::Stroke::new(1.0_f32, look.bar_line));
    let hot = if look.on_bar == ui.visuals().strong_text_color() { ui.visuals().selection.bg_fill } else { look.on_bar.gamma_multiply(0.22) };
    let edge = if phone { 8. } else { 4. };
    let mut row = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(egui::vec2(edge, 0.)).with_max_y(rect.bottom() - 1.)).layout(Layout::left_to_right(Align::Center)));
    row.spacing_mut().item_spacing.x = 2.;
    let mut b = BarButton { hot, color: look.on_bar, high: if phone { 40. } else { 28. }, size: if phone { 15. } else { style::BODY } };
    let logo = brand.logo.as_ref().map(|s| here.gallery.get(here.link, &Sent::Brand(BrandPicture::Logo, s.clone())));
    let home = match (phone, page) {
        // On a phone the page's name stands where the server's does.
        (true, Page::Home) | (false, _) => brand.name.clone(),
        (true, p) => p.name(),
    };
    let titled = b.size;
    if phone {
        b.size = 18.;
    }
    if b.show(&mut row, Face::Home(logo), &home, false, 0).clicked() {
        here.go = Some(Page::Home);
    }
    b.size = titled;
    if !phone && *page != Page::Home {
        let (line, _) = row.allocate_exact_size(egui::vec2(13., 18.), Sense::hover());
        row.painter().vline(line.center().x, line.y_range(), egui::Stroke::new(1.0_f32, look.on_bar.gamma_multiply(0.3)));
        // A document belongs to the page it was opened on.
        let on = if matches!(page, Page::Document(_)) { from } else { page };
        for (to, _, icon) in here.apps() {
            let new = if *to == Page::Mail { here.feeds.new_mail() } else { 0 };
            if b.show(&mut row, Face::Icon(*icon), &to.name(), to == on, new).clicked() {
                here.go = Some(to.clone());
            }
        }
    }
    let mut off = false;
    row.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let r = b.show(ui, Face::Menu, &here.me.name, false, 0);
        egui::Popup::menu(&r).show(|ui| {
            ui.set_min_width(200.);
            widgets::caption(ui, &here.me.full());
            ui.separator();
            if widgets::menu_item(ui, Page::Settings.name(), true).clicked() {
                here.go = Some(Page::Settings);
            }
            off = widgets::menu_item(ui, t!("top-log-off"), true).clicked();
        });
    });
    off
}

/// What a button of the bar has beside its words.
enum Face {
    /// The brand's logo, or a house.
    Home(Option<Shown>),
    Icon(Icon),
    /// The triangle of a menu, after the words.
    Menu,
}

struct BarButton {
    hot: Color32,
    color: Color32,
    high: f32,
    size: f32,
}

impl BarButton {
    fn show(&self, ui: &mut egui::Ui, face: Face, text: &str, on: bool, count: usize) -> egui::Response {
        let font = match face {
            Face::Home(_) => style::title_font(self.size),
            Face::Icon(_) | Face::Menu => style::text_font(self.size, on),
        };
        let words = ui.painter().layout_no_wrap(text.to_string(), font, self.color);
        let badge = (count > 0).then(|| ui.painter().layout_no_wrap(count.to_string(), style::text_font(style::SMALL, false), Color32::WHITE));
        let extra = match face {
            Face::Home(_) => 25.,
            Face::Icon(_) => 23.,
            Face::Menu => 16.,
        };
        let badge_wide = badge.as_ref().map_or(0., |b| (b.size().x + 8.).max(16.) + 7.);
        let (rect, r) = ui.allocate_exact_size(egui::vec2(20. + extra + words.size().x + badge_wide, self.high), Sense::click());
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, text));
        if on || r.hovered() {
            ui.painter().rect_filled(rect, style::RADIUS, if on { self.hot } else { self.hot.gamma_multiply(0.5) });
        }
        let y = rect.center().y;
        let mut x = rect.left() + 10.;
        match &face {
            Face::Home(Some(Shown::Here { texture, .. })) => {
                paint::contain(ui, texture, Rect::from_center_size(egui::pos2(x + 8., y), egui::Vec2::splat(20.)));
                x += extra;
            }
            Face::Home(_) => {
                icons::paint(ui.painter(), Icon::Home, egui::pos2(x + 8., y), 16., self.color);
                x += extra;
            }
            Face::Icon(i) => {
                icons::paint(ui.painter(), *i, egui::pos2(x + 8., y), 16., self.color);
                x += extra;
            }
            Face::Menu => paint::triangle(ui, egui::pos2(rect.right() - 14., y), self.color),
        }
        let size = words.size();
        ui.painter().galley(egui::pos2(x, y - size.y / 2.), words, self.color);
        if let Some(n) = badge {
            let pill = Rect::from_min_size(egui::pos2(x + size.x + 7., y - 8.), egui::vec2((n.size().x + 8.).max(16.), 16.));
            ui.painter().rect_filled(pill, 8., style::accent_fill(ui.visuals()));
            ui.painter().galley(pill.center() - n.size() / 2., n, Color32::WHITE);
        }
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_there_only_with_its_service() {
        let there = |has: &[Service]| APPS.iter().filter(|(p, _, _)| p.offered(has)).map(|(p, _, _)| p.slug()).collect::<Vec<_>>();
        assert_eq!(there(&[Service::File, Service::Mail, Service::Print]), ["files", "mail", "print", "desktop"]);
        assert_eq!(there(&[Service::File]), ["files", "desktop"]);
        assert_eq!(there(&[Service::Mail]), ["mail"]);
        assert!(there(&[]).is_empty() && Page::Home.offered(&[]) && Page::Settings.offered(&[]));
        let printed = document::Subject { what: What::Printed(1), name: String::new(), file_type: 0, version: 1 };
        assert!(!Page::Document(printed).offered(&[Service::File, Service::Mail]));
    }

    #[test]
    fn a_page_loaded_again_comes_back_to_where_it_was() {
        for (page, _, _) in APPS {
            assert_eq!(Page::kept(page.slug()), page);
        }
        assert_eq!(Page::kept(Page::Settings.slug()), Page::Settings);
        assert_eq!(Page::kept("no-such-page"), Page::Home);
    }
}
