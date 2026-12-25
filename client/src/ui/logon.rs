//! The log on: the name over a plain card.

use super::{narrow, paint};
use crate::art::{Gallery, Sent, Shown};
use crate::link::{Ask, BrandPicture, Call, Link, Problem};
use crate::theme::{Brand, Look};
use drongo_manager::ui::{style, widgets};
use eframe::egui::{self, Align2, Color32, CornerRadius, Margin, Rect};
use serde_json::Value;

#[derive(Default)]
pub struct State {
    /// The server's address, where the person says it.
    server: Option<String>,
    /// The address that is connected to.
    connected: String,
    name: String,
    password: String,
    answer: Ask<Value>,
    /// The last session ended by itself.
    ended: bool,
    /// The field to type in first has had the focus.
    placed: bool,
    /// Logging on waits for the server's address to be taken.
    due: bool,
}

pub enum Did {
    LoggedOn,
    /// Connect to this address.
    Server(String),
}

impl State {
    pub fn new(server: Option<String>) -> State {
        State { connected: server.clone().unwrap_or_default(), server, ..State::default() }
    }

    /// After a session that ended, for who had it.
    pub fn ended(server: Option<String>, name: String) -> State {
        State { name, ended: true, ..State::new(server) }
    }
}

const FIELD: f32 = 40.;
const PADDING: f32 = 30.;

/// Only what is behind the card, until it is known whether to log on.
pub fn waiting(root: &mut egui::Ui, link: &mut Link, gallery: &mut Gallery, look: &Look, brand: &Brand) {
    egui::CentralPanel::default().frame(egui::Frame::new()).show(root, |ui| paint::wallpaper(ui, link, gallery, look, brand, ui.max_rect()));
}

pub fn show(root: &mut egui::Ui, link: &mut Link, gallery: &mut Gallery, look: &Look, brand: &Brand, st: &mut State) -> Option<Did> {
    if st.answer.poll(link) {
        if st.answer.ok().is_some() {
            return Some(Did::LoggedOn);
        }
        st.placed = false;
    }
    if std::mem::take(&mut st.due) {
        send(link, st);
    }
    let phone = narrow(root.ctx());
    let mut did = None;
    egui::CentralPanel::default().frame(egui::Frame::new()).show(root, |ui| {
        let room = ui.max_rect();
        paint::wallpaper(ui, link, gallery, look, brand, room);
        let logo = brand.logo.as_ref().map(|s| gallery.get(link, &Sent::Brand(BrandPicture::Logo, s.clone())));
        let wide = if phone { room.width() - 40. } else { 380. };
        let fields = if st.server.is_some() { 3. } else { 2. };
        let said = st.ended || st.answer.problem().is_some();
        let high = 2. * PADDING + fields * (FIELD + 23. + 18.) + FIELD + 4. + if said { 34. } else { 0. };
        let logo_high = if logo.is_some() { 90. } else { 0. };
        let above = logo_high + 40. + 26.;
        let top = if phone { room.top() + 120. } else { (room.center().y - 20. - (above + high) / 2.).max(room.top() + 20.) };
        let x = room.center().x;
        if let Some(Shown::Here { texture, .. }) = &logo {
            let tile = Rect::from_center_size(egui::pos2(x, top + 36.), egui::Vec2::splat(72.));
            paint::shadow(ui, tile, 17, 6, 18, 76);
            ui.painter().rect_filled(tile, 17., look.bar);
            paint::contain(ui, texture, tile.shrink(12.));
        }
        let title = style::title_font(if phone { 28. } else { 32. });
        paint::text(ui, egui::pos2(x, top + logo_high + 20.), Align2::CENTER_CENTER, &brand.name, title, crate::theme::text_on(crate::theme::mix(look.ground[0], look.ground[1], 0.4)), room.width() - 24.);
        let card = Rect::from_min_size(egui::pos2(x - wide / 2., top + above), egui::vec2(wide, high));
        paint::shadow(ui, card, 12, 16, 44, 82);
        ui.painter().rect_filled(card, 12., style::page_fill(ui.visuals()));
        let mut form = ui.new_child(egui::UiBuilder::new().max_rect(card.shrink(PADDING)));
        did = fill(&mut form, link, st);
    });
    did
}

fn fill(ui: &mut egui::Ui, link: &mut Link, st: &mut State) -> Option<Did> {
    ui.spacing_mut().item_spacing.y = 6.;
    let waiting = st.answer.waiting();
    let problem = st.answer.problem().cloned();
    if st.ended && problem.is_none() {
        ui.vertical_centered(|ui| widgets::quiet(ui, t!("logon-ended")));
        ui.add_space(12.);
    }
    let first = !std::mem::replace(&mut st.placed, true);
    let mut entered = false;
    if let Some(server) = &mut st.server {
        let r = field(ui, &t!("logon-server"), server, false, false, !waiting);
        entered |= r.lost_focus();
    }
    let name = field(ui, &t!("logon-name"), &mut st.name, false, false, !waiting);
    let wrong = problem == Some(Problem::WrongPassword);
    let password = field(ui, &t!("logon-password"), &mut st.password, true, wrong, !waiting);
    if first {
        if st.name.is_empty() { name.request_focus() } else { password.request_focus() }
    }
    if let Some(p) = &problem {
        let words = if wrong { t!("problem-wrong-password") } else { p.words() };
        ui.add(egui::Label::new(egui::RichText::new(words).color(if ui.visuals().dark_mode { style::error(ui.visuals()) } else { style::DESTRUCTIVE })).wrap());
        ui.add_space(12.);
    }
    let ready = !st.name.trim().is_empty() && !st.password.is_empty() && st.server.as_ref().is_none_or(|s| !s.trim().is_empty());
    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
    entered |= name.lost_focus() || password.lost_focus();
    if enter && name.lost_focus() && st.password.is_empty() {
        password.request_focus();
    }
    ui.add_space(4.);
    let words = egui::RichText::new(t!("logon-button")).color(Color32::WHITE).font(style::text_font(15., true));
    let button = egui::Button::new(words).fill(style::accent_fill(ui.visuals())).stroke(egui::Stroke::NONE).corner_radius(CornerRadius::same(5)).min_size(egui::vec2(ui.available_width(), FIELD));
    let pressed = ui.vertical_centered_justified(|ui| ui.add_enabled(!waiting, button)).inner.clicked();
    if !waiting && ready && (pressed || enter && entered) {
        if let Some(address) = st.server.as_ref().map(|s| s.trim().to_string()).filter(|a| *a != st.connected) {
            st.connected.clone_from(&address);
            st.due = true;
            return Some(Did::Server(address));
        }
        send(link, st);
    } else if pressed {
        if st.name.trim().is_empty() { name.request_focus() } else { password.request_focus() }
    }
    None
}

fn send(link: &mut Link, st: &mut State) {
    st.ended = false;
    st.answer.send(link, Call::LogOn { name: st.name.trim().to_string(), password: std::mem::take(&mut st.password) });
}

fn field(ui: &mut egui::Ui, label: &str, text: &mut String, secret: bool, wrong: bool, enabled: bool) -> egui::Response {
    let heading = widgets::quiet(ui, label);
    let id = ui.scope_id().with(label);
    let edge = if wrong { if ui.visuals().dark_mode { style::error(ui.visuals()) } else { style::DESTRUCTIVE } } else { style::field_stroke(ui.visuals()).color };
    let r = ui.scope(|ui| {
        let v = ui.visuals_mut();
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.noninteractive] {
            w.corner_radius = CornerRadius::same(5);
        }
        v.widgets.inactive.bg_stroke.color = edge;
        v.selection.stroke.color = style::accent(v);
        let edit = egui::TextEdit::singleline(text)
            .id(id)
            .font(style::text_font(15., false))
            .password(secret)
            .margin(Margin::symmetric(12, 8))
            .min_size(egui::vec2(0., FIELD))
            .align(Align2::LEFT_CENTER)
            .desired_width(ui.available_width());
        ui.add_enabled(enabled, edit)
    });
    let r = r.inner.labelled_by(heading.id);
    if r.has_focus() {
        let ring = egui::Stroke::new(3.0_f32, style::accent(ui.visuals()).gamma_multiply(0.2));
        ui.painter().rect_stroke(r.rect, 5., ring, egui::StrokeKind::Outside);
    }
    ui.add_space(12.);
    r
}
