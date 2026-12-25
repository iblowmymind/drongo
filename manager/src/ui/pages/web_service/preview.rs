//! The web client's log on and home page as they will look, small.

use super::super::super::icons::{self, Icon};
use super::super::super::style;
use super::super::super::theme::{self, Look, Theme};
use eframe::egui::{self, epaint, Align2, Color32, Painter, Pos2, Rect, Stroke, TextureHandle, Vec2};

pub(super) struct Shown<'a> {
    pub name: &'a str,
    pub theme: Theme,
    pub dark: bool,
    pub logo: Option<&'a TextureHandle>,
    pub background: Option<&'a TextureHandle>,
}

/// The size of the window drawn.
const WINDOW: Vec2 = Vec2::new(1345., 842.);

/// A page at `at`, everything in it by the client's own measures.
struct Page<'a> {
    painter: Painter,
    at: Rect,
    k: f32,
    visuals: egui::Visuals,
    look: Look,
    fill: Color32,
    accent: Color32,
    shown: &'a Shown<'a>,
}

pub(super) fn show(ui: &mut egui::Ui, shown: &Shown) {
    let room = ui.available_rect_before_wrap();
    ui.allocate_rect(room, egui::Sense::hover());
    ui.painter().rect_filled(room, 0., style::chrome_fill(ui.visuals()));
    let k = ((room.width() - 32.) / WINDOW.x).min((room.height() - 54.) / (2. * WINDOW.y)).min(0.5);
    if k < 0.1 {
        return;
    }
    let visuals = ui.ctx().style_of(if shown.dark { egui::Theme::Dark } else { egui::Theme::Light }).visuals.clone();
    let tints = theme::tints(shown.theme);
    let tint = if shown.dark { tints.dark } else { tints.light };
    let (fill, accent) = tint.map_or_else(|| (style::accent_fill(&visuals), style::accent(&visuals)), |t| (t.fill, t.accent));
    let size = WINDOW * k;
    let top = room.center().y - size.y - 9.;
    for n in 0..2u8 {
        let at = Rect::from_min_size(egui::pos2(room.center().x - size.x / 2., top + f32::from(n) * (size.y + 18.)), size);
        shadow(ui.painter(), at, 0., 4., 14., 60);
        let page = Page { painter: ui.painter().with_clip_rect(at.intersect(ui.clip_rect())), at, k, look: Look::new(shown.theme, &visuals), visuals: visuals.clone(), fill, accent, shown };
        if n == 0 { page.log_on() } else { page.home() }
    }
}

/// A picture whole in `rect`, in its own proportions.
pub(super) fn contain(painter: &Painter, t: &TextureHandle, rect: Rect) {
    let size = t.size_vec2();
    let k = (rect.width() / size.x).min(rect.height() / size.y);
    painter.image(t.id(), Rect::from_center_size(rect.center(), size * k), Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.)), Color32::WHITE);
}

fn shadow(painter: &Painter, rect: Rect, radius: f32, down: f32, blur: f32, dark: u8) {
    let s = epaint::Shadow { offset: [0, down.round() as i8], blur: blur.round() as u8, spread: 0, color: Color32::from_black_alpha(dark) };
    painter.add(s.as_shape(rect, radius));
}

impl Page<'_> {
    fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.at.min + egui::vec2(x, y) * self.k, egui::vec2(w, h) * self.k)
    }

    fn text(&self, x: f32, y: f32, align: Align2, text: &str, (size, strong): (f32, bool), color: Color32) {
        self.painter.text(self.at.min + egui::vec2(x, y) * self.k, align, text, style::text_font(size * self.k, strong), color);
    }

    /// Words that are the person's own: a line in their place.
    fn words(&self, x: f32, y: f32, w: f32, color: Color32) {
        self.painter.rect_filled(self.rect(x, y - 3., w, 6.), 3. * self.k, color.gamma_multiply(0.35));
    }

    fn card(&self, rect: Rect, radius: f32) {
        shadow(&self.painter, rect, radius * self.k, 10. * self.k, 28. * self.k, 66);
        self.painter.rect_filled(rect, radius * self.k, style::page_fill(&self.visuals));
    }

    fn wallpaper(&self) {
        match self.shown.background {
            Some(t) => theme::cover(&self.painter, &self.look, t, self.at),
            None => theme::ground(&self.painter, &self.look, self.at),
        }
    }

    fn log_on(&self) {
        self.wallpaper();
        let x = WINDOW.x / 2.;
        let logo = if self.shown.logo.is_some() { 90. } else { 0. };
        let top = 401. - (logo + 66. + 282.) / 2.;
        if let Some(t) = self.shown.logo {
            let tile = self.rect(x - 36., top, 72., 72.);
            self.painter.rect_filled(tile, 17. * self.k, self.look.bar);
            contain(&self.painter, t, tile.shrink(12. * self.k));
        }
        let ground = theme::mix(self.look.ground[0], self.look.ground[1], 0.4);
        self.text(x, top + logo + 20., Align2::CENTER_CENTER, self.shown.name, (32., true), theme::text_on(ground));
        let top = top + logo + 66.;
        self.card(self.rect(x - 190., top, 380., 282.), 12.);
        let second = style::secondary(&self.visuals);
        for (n, label) in [t!("logon-name"), t!("logon-password")].iter().enumerate() {
            let y = top + 30. + n as f32 * 81.;
            self.text(x - 160., y, Align2::LEFT_TOP, label, (13., false), second);
            self.painter.rect(self.rect(x - 160., y + 23., 320., 40.), 5. * self.k, style::field_fill(&self.visuals), style::field_stroke(&self.visuals), egui::StrokeKind::Inside);
        }
        self.painter.rect_filled(self.rect(x - 160., top + 212., 320., 40.), 5. * self.k, self.fill);
        self.text(x, top + 232., Align2::CENTER_CENTER, &t!("logon-button"), (15., true), Color32::WHITE);
    }

    fn app(&self, y: f32, icon: Icon, name: &str) {
        let tile = self.rect(32., y, 64., 64.);
        self.painter.rect_filled(tile, 15. * self.k, self.look.tile);
        icons::paint(&self.painter, icon, tile.center(), 36. * self.k, self.look.accent);
        self.text(64., y + 73., Align2::CENTER_TOP, name, (13., true), Color32::WHITE);
    }

    fn home(&self) {
        self.wallpaper();
        let bar = 38.;
        self.painter.rect_filled(self.rect(0., bar, 128., WINDOW.y), 0., Color32::from_black_alpha(51));
        let strip = self.rect(0., 0., WINDOW.x, bar);
        self.painter.rect_filled(strip, 0., self.look.bar);
        self.painter.hline(strip.x_range(), strip.bottom(), Stroke::new(1., self.look.bar_line));
        let mut x = 16.;
        if let Some(t) = self.shown.logo {
            contain(&self.painter, t, self.rect(x, 7., 24., 24.));
            x += 34.;
        }
        self.text(x, bar / 2., Align2::LEFT_CENTER, self.shown.name, (13., true), self.look.on_bar);
        self.words(WINDOW.x - 106., bar / 2., 90., self.look.on_bar);
        let apps = [(Icon::Folder, t!("web-service-app-files")), (Icon::Mail, t!("web-service-app-mail")), (Icon::Printer, t!("web-service-app-print")), (Icon::Desktop, t!("web-service-app-desktop"))];
        for (n, (icon, name)) in apps.iter().enumerate() {
            self.app(bar + 32. + n as f32 * 120., *icon, name);
        }
        self.app(WINDOW.y - 118., Icon::Gear, &t!("web-service-app-settings"));
        let on = self.look.on_ground;
        self.text(168., bar + 30., Align2::LEFT_TOP, &t!("web-service-recent"), (18., true), on);
        for n in 0..5u8 {
            let x = 168. + f32::from(n) * 238.;
            let page = self.rect(x, bar + 70., 184., 238.);
            shadow(&self.painter, page, 0., 8. * self.k, 20. * self.k, 87);
            self.painter.rect_filled(page, 0., Color32::WHITE);
            for line in 0..13u8 {
                let w = if line % 5 == 4 { 80. } else { 140. };
                self.painter.rect_filled(self.rect(x + 22., bar + 96. + f32::from(line) * 14., w, 4.), 0., Color32::from_gray(190));
            }
            self.words(x, bar + 326., 130., on);
        }
        self.mail(self.rect(168., 420., 584., 390.));
        self.printing(self.rect(780., 420., 525., 390.));
    }

    fn mail(&self, rect: Rect) {
        self.card(rect, 10.);
        let (body, second) = (self.visuals.text_color(), style::secondary(&self.visuals));
        self.text(188., 445., Align2::LEFT_CENTER, &t!("web-service-mail"), (18., true), self.visuals.strong_text_color());
        for n in 0..4u8 {
            let y = 470. + f32::from(n) * 85.;
            self.painter.hline(self.rect(188., y, 562., 0.).x_range(), self.rect(0., y, 0., 0.).top(), style::hairline(&self.visuals));
            if n < 2 {
                self.painter.circle_filled(self.rect(192.5, y + 42., 0., 0.).min, 4.5 * self.k, self.accent);
            }
            self.words(209., y + 32., 120., body);
            self.words(209., y + 54., 260., second);
            self.words(692., y + 42., 40., second);
        }
    }

    fn printing(&self, rect: Rect) {
        self.card(rect, 10.);
        let (body, second) = (self.visuals.text_color(), style::secondary(&self.visuals));
        self.text(800., 445., Align2::LEFT_CENTER, &t!("web-service-printing"), (18., true), self.visuals.strong_text_color());
        let page = self.rect(800., 472., 194., 251.);
        self.painter.rect(page, 0., Color32::WHITE, style::line(&self.visuals), egui::StrokeKind::Outside);
        for line in 0..14u8 {
            self.painter.rect_filled(self.rect(822., 498. + f32::from(line) * 14., if line % 5 == 4 { 90. } else { 150. }, 4.), 0., Color32::from_gray(190));
        }
        self.words(1014., 484., 190., body);
        self.words(1014., 508., 110., second);
        self.words(1014., 680., 130., body);
        self.words(1014., 712., 100., body);
    }
}
