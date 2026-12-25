//! The Appearance tab: the address, the brand and the colors, with the
//! client's own pages in them beside.

use super::super::super::kit::{self, Draft, Fetch, Here};
use super::super::super::theme::{self, Colors, Theme};
use super::super::super::{frame, picture, style, widgets};
use super::{preview, Status};
use crate::host::{self, Pick, Picking};
use eframe::egui::{self, ecolor::Hsva, Color32, Rect, Sense, TextureHandle, Vec2};
use serde::Deserialize;
use serde_json::{json, Value};

/// The largest picture the server takes.
const MAX_PICTURE: usize = 4 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Which {
    Logo,
    Background,
}

impl Which {
    const ALL: [Which; 2] = [Which::Logo, Which::Background];

    fn key(self) -> &'static str {
        match self {
            Which::Logo => "logo",
            Which::Background => "background",
        }
    }
}

/// A picture as edited.
#[derive(Clone, Debug, Default, PartialEq)]
enum Chosen {
    #[default]
    None,
    /// The server's, by its stamp.
    Kept(String),
    /// The nth chosen here.
    New(usize),
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Edit {
    address: String,
    name: String,
    theme: Theme,
    logo: Chosen,
    background: Chosen,
}

impl Edit {
    fn picture(&mut self, which: Which) -> &mut Chosen {
        match which {
            Which::Logo => &mut self.logo,
            Which::Background => &mut self.background,
        }
    }
}

/// `webClient.picture`.
#[derive(Deserialize)]
struct Data {
    data: Option<String>,
}

/// A picture on the page, and where it came from.
#[derive(Default)]
struct Slot {
    texture: Option<TextureHandle>,
    shown: Chosen,
    fetch: Fetch<Data>,
    /// The bytes of the one chosen here.
    bytes: Vec<u8>,
    picking: Option<Picking>,
}

#[derive(Default)]
pub(super) struct Appearance {
    draft: Draft<Edit>,
    /// The server's, as `draft` has it.
    was: Edit,
    slots: [Slot; 2],
    /// How many pictures were chosen here.
    count: usize,
    refused: bool,
    dark: bool,
    /// The colors as they are typed: light, then dark.
    typed: [String; 8],
    of: Option<Theme>,
}

/// The four colors' names.
fn color_names() -> [String; 4] {
    [t!("web-client-bar"), t!("web-client-background"), t!("web-client-accent"), t!("web-client-icons")]
}

fn theme_name(t: Theme) -> String {
    match t {
        Theme::Default => t!("web-client-theme-default"),
        Theme::Gray => t!("web-client-theme-gray"),
        Theme::Teal => t!("web-client-theme-teal"),
        Theme::Green => t!("web-client-theme-green"),
        Theme::Plum => t!("web-client-theme-plum"),
        Theme::Brick => t!("web-client-theme-brick"),
        Theme::Own { .. } => t!("web-client-theme-own"),
    }
}

/// `theme` with its `n`th color (light, then dark) another.
fn with(theme: Theme, n: usize, color: Color32) -> Theme {
    let (mut light, mut dark) = (theme.colors(false).all(), theme.colors(true).all());
    if let Some(c) = light.iter_mut().chain(&mut dark).nth(n) {
        *c = color;
    }
    Theme::Own { light: Colors::of(light), dark: Colors::of(dark) }
}

impl Appearance {
    /// Take in what the server says and what was picked.
    pub fn follow(&mut self, ctx: &egui::Context, here: &mut Here, s: &Status) {
        let kept = |stamp: &Option<String>| stamp.clone().map_or(Chosen::None, Chosen::Kept);
        self.was = Edit { address: s.address.clone(), name: s.name.clone(), theme: s.theme(), logo: kept(&s.logo), background: kept(&s.background) };
        // One draft each server: the page's state is the server's own.
        self.draft.follow("web client", self.was.clone());
        for (which, slot) in Which::ALL.into_iter().zip(&mut self.slots) {
            if let Some(path) = slot.picking.as_mut().and_then(Picking::take) {
                slot.picking = None;
                let Some(path) = path.first() else { continue };
                let bytes = kit::read_file(path).unwrap_or_default();
                let image = (bytes.len() <= MAX_PICTURE).then(|| picture::pixels(&bytes)).flatten();
                self.refused = image.is_none();
                let Some(image) = image else { continue };
                self.count += 1;
                let now = Chosen::New(self.count);
                (slot.bytes, slot.texture, slot.shown) = (bytes, Some(texture(ctx, image)), now.clone());
                *self.draft.now.picture(which) = now;
            }
            let now = self.draft.now.picture(which).clone();
            if slot.fetch.poll(here.conn) {
                let data = slot.fetch.ok().and_then(|d| crate::base64::decode(d.data.as_deref()?));
                slot.texture = data.and_then(|b| picture::pixels(&b)).map(|i| texture(ctx, i));
            }
            if slot.shown != now {
                slot.texture = None;
                slot.shown = now.clone();
                if matches!(now, Chosen::Kept(_)) {
                    slot.fetch.request(here.conn, "webClient.picture", json!({"which": which.key()}));
                } else {
                    slot.fetch.expire();
                }
            }
        }
        if self.of != Some(self.draft.now.theme) {
            let t = self.draft.now.theme;
            for (text, c) in self.typed.iter_mut().zip(t.colors(false).all().into_iter().chain(t.colors(true).all())) {
                // What is being typed stays as it is typed.
                if theme::parse_hex(text) != Some(c) {
                    *text = theme::hex(c);
                }
            }
            self.of = Some(t);
        }
    }

    pub fn buttons(&mut self, ui: &mut egui::Ui, here: &mut Here) {
        if !self.draft.buttons(ui, here.may("webClient.appearance.set") && here.settled()) {
            return;
        }
        let (was, now) = (&self.was, &self.draft.now);
        if was.name != now.name || was.theme != now.theme {
            here.change(t!("web-client-saved"), "webClient.appearance.set", json!({"name": now.name.trim(), "theme": now.theme.json()}));
        }
        for (which, slot) in Which::ALL.into_iter().zip(&self.slots) {
            let (before, after, done) = match which {
                Which::Logo => (&was.logo, &now.logo, t!("web-client-saved-logo")),
                Which::Background => (&was.background, &now.background, t!("web-client-saved-picture")),
            };
            if before == after {
                continue;
            }
            let data = match after {
                Chosen::New(_) => Value::String(crate::base64::encode(&slot.bytes)),
                Chosen::None | Chosen::Kept(_) => Value::Null,
            };
            here.change(done, "webClient.picture.set", json!({"which": which.key(), "data": data}));
        }
        // Last, as whoever is on the client is logged off by it.
        if was.address != now.address {
            here.change(t!("web-client-moved", address = now.address.trim()), "webClient.serve", json!({"address": now.address.trim()}));
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, here: &mut Here, _: &Status) {
        let may = here.may("webClient.appearance.set");
        frame::pane(ui, frame::At::Left, "web-client-appearance", 464., |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.add_enabled_ui(may, |ui| self.fields(ui, here));
            });
        });
        let dark = &mut self.dark;
        frame::band(ui, &t!("web-client-preview"), |ui| {
            frame::right(ui, |ui| kit::segmented(ui, &[(true, t!("web-client-dark")), (false, t!("web-client-light"))], dark, true));
        });
        let name = if self.draft.now.name.trim().is_empty() { server_name(here) } else { self.draft.now.name.trim().to_string() };
        let [logo, background] = &self.slots;
        preview::show(ui, &preview::Shown { name: &name, theme: self.draft.now.theme, dark: self.dark, logo: logo.texture.as_ref(), background: background.texture.as_ref() });
    }

    fn fields(&mut self, ui: &mut egui::Ui, here: &Here) {
        frame::padded(ui, |ui| form(ui, &t!("web-client-address"), style::CONTROL, |ui| {
            ui.add(widgets::text_edit(&mut self.draft.now.address).desired_width(f32::INFINITY));
        }));
        line(ui);
        frame::band(ui, &t!("web-client-brand"), |_| {});
        let refused = self.refused;
        frame::padded(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 10.;
            form(ui, &t!("web-client-name"), style::CONTROL, |ui| {
                ui.add(widgets::text_edit(&mut self.draft.now.name).hint_text(server_name(here)).char_limit(60).desired_width(f32::INFINITY));
            });
            self.picture(ui, Which::Logo);
            self.picture(ui, Which::Background);
            if refused {
                widgets::warning(ui, &t!("web-client-not-a-picture"));
            }
        });
        line(ui);
        let theme = &mut self.draft.now.theme;
        frame::band(ui, &t!("web-client-theme"), |ui| {
            frame::right(ui, |ui| {
                if ui.add_enabled(*theme != Theme::Default, egui::Button::new(t!("web-client-use-default"))).clicked() {
                    *theme = Theme::Default;
                }
            });
        });
        frame::padded(ui, |ui| self.themes(ui));
    }

    fn picture(&mut self, ui: &mut egui::Ui, which: Which) {
        let (label, title, wide) = match which {
            Which::Logo => (t!("web-client-logo"), t!("web-client-choose-logo"), 36.),
            Which::Background => (t!("web-client-picture"), t!("web-client-choose-picture"), 58.),
        };
        let bar = theme::Look::new(self.draft.now.theme, ui.visuals()).bar;
        let now = self.draft.now.picture(which);
        let [logo, background] = &mut self.slots;
        let slot = match which {
            Which::Logo => logo,
            Which::Background => background,
        };
        let high = if slot.texture.is_some() { 36. } else { style::CONTROL };
        form(ui, &label, high, |ui| {
            if let Some(t) = &slot.texture {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(wide, 36.), Sense::hover());
                match which {
                    // It stands on the bar's color on the client's pages.
                    Which::Logo => {
                        ui.painter().rect_filled(rect, 3., bar);
                        preview::contain(ui.painter(), t, rect.shrink(5.));
                    }
                    Which::Background => theme::cover(ui.painter(), &theme::Look::new(Theme::Default, &egui::Visuals::light()), t, rect),
                }
            }
            let mut choose = ui.button(t!("web-client-choose"));
            choose.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &title));
            if choose.clicked() {
                choose.mark_changed();
                slot.picking = Some(host::pick(&title, Pick::File));
            }
            if *now != Chosen::None && ui.button(t!("web-client-remove")).clicked() {
                *now = Chosen::None;
            }
        });
    }

    fn themes(&mut self, ui: &mut egui::Ui) {
        let now = self.draft.now.theme;
        let own = match now {
            Theme::Own { .. } => now,
            Theme::Default | Theme::Gray | Theme::Teal | Theme::Green | Theme::Plum | Theme::Brick => Theme::Own { light: now.colors(false), dark: now.colors(true) },
        };
        let all: Vec<Theme> = Theme::READY.into_iter().chain([own]).collect();
        ui.add_space(4.);
        for (n, four) in all.chunks(4).enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 14.;
                ui.add_space(3.);
                for t in four {
                    if tile(ui, *t, *t == now).clicked() {
                        self.draft.now.theme = *t;
                    }
                }
            });
            ui.add_space(if n == 0 { 12. } else { 8. });
        }
        egui::Grid::new("web-client-colors").num_columns(3).spacing([12., 8.]).min_col_width(92.).show(ui, |ui| {
            ui.label("");
            widgets::quiet(ui, t!("web-client-light"));
            widgets::quiet(ui, t!("web-client-dark"));
            ui.end_row();
            for (k, name) in color_names().iter().enumerate() {
                widgets::quiet(ui, name);
                self.color(ui, k, t!("web-client-color-light", color = name));
                self.color(ui, k + 4, t!("web-client-color-dark", color = name));
                ui.end_row();
            }
        });
    }

    /// The `n`th color: a swatch that opens the picker, and its number.
    fn color(&mut self, ui: &mut egui::Ui, n: usize, label: String) {
        let theme = self.draft.now.theme;
        let Some(color) = theme.colors(false).all().into_iter().chain(theme.colors(true).all()).nth(n) else { return };
        let Some(text) = self.typed.get_mut(n) else { return };
        ui.horizontal(|ui| {
            ui.set_min_width(162.);
            ui.spacing_mut().item_spacing.x = 7.;
            let (rect, r) = ui.allocate_exact_size(Vec2::splat(24.), Sense::click());
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
            ui.painter().rect(rect, 3., color, if r.has_focus() { egui::Stroke::new(2., style::accent(ui.visuals())) } else { style::field_stroke(ui.visuals()) }, egui::StrokeKind::Inside);
            egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                if let Some(c) = pick(ui, color) {
                    self.draft.now.theme = with(theme, n, c);
                }
            });
            let wrong = theme::parse_hex(text).is_none();
            let mut edit = widgets::text_edit(text).desired_width(68.).char_limit(7);
            if wrong {
                edit = edit.text_color(style::error(ui.visuals()));
            }
            let r = ui.add(edit);
            if let Some(c) = theme::parse_hex(text).filter(|c| r.changed() && *c != color) {
                self.draft.now.theme = with(theme, n, c);
            }
            if r.lost_focus() && theme::parse_hex(text).is_none() {
                *text = theme::hex(color);
            }
        });
    }
}

/// A field of a color's shades over a strip of its hues; the color picked.
fn pick(ui: &mut egui::Ui, color: Color32) -> Option<Color32> {
    let kept = ui.scope_id().with("picked");
    // Black and gray have no hue of their own: the last one stays.
    let mut now = ui.data(|d| d.get_temp::<Hsva>(kept)).filter(|h| Color32::from(*h) == color).unwrap_or_else(|| Hsva::from(color));
    let (field, r) = ui.allocate_exact_size(egui::vec2(220., 160.), Sense::click_and_drag());
    let mut mesh = egui::Mesh::default();
    for (y, x) in (0..=16u8).flat_map(|y| (0..=16u8).map(move |x| (f32::from(y) / 16., f32::from(x) / 16.))) {
        mesh.colored_vertex(field.lerp_inside(egui::vec2(x, y)), Hsva::new(now.h, x, 1. - y, 1.).into());
    }
    grid(&mut mesh, 16, 16);
    ui.painter().add(egui::Shape::mesh(mesh));
    let mut moved = false;
    if let Some(at) = pressed(&r) {
        (now.s, now.v, moved) = (at.x, 1. - at.y, true);
    }
    ui.add_space(6.);
    let (strip, r) = ui.allocate_exact_size(egui::vec2(220., 18.), Sense::click_and_drag());
    let mut mesh = egui::Mesh::default();
    for (y, x) in [0., 1.].into_iter().flat_map(|y| (0..=36u8).map(move |x| (y, f32::from(x) / 36.))) {
        mesh.colored_vertex(strip.lerp_inside(egui::vec2(x, y)), Hsva::new(x, 1., 1., 1.).into());
    }
    grid(&mut mesh, 36, 1);
    ui.painter().add(egui::Shape::mesh(mesh));
    if let Some(at) = pressed(&r) {
        (now.h, moved) = (at.x.min(0.999), true);
    }
    let at = field.lerp_inside(egui::vec2(now.s, 1. - now.v));
    ui.painter().circle(at, 6., now, egui::Stroke::new(2., Color32::WHITE));
    ui.painter().circle_stroke(at, 7., egui::Stroke::new(1., Color32::from_black_alpha(140)));
    let mark = Rect::from_center_size(strip.lerp_inside(egui::vec2(now.h, 0.5)), egui::vec2(5., 20.));
    ui.painter().rect(mark, 2., Color32::WHITE, egui::Stroke::new(1., Color32::from_black_alpha(140)), egui::StrokeKind::Inside);
    if !moved {
        return None;
    }
    let c = Color32::from(now);
    ui.data_mut(|d| d.insert_temp(kept, now));
    Some(c)
}

/// Where a field is pressed, 0 to 1 both ways.
fn pressed(r: &egui::Response) -> Option<Vec2> {
    let at = r.interact_pointer_pos()? - r.rect.min;
    Some(egui::vec2((at.x / r.rect.width()).clamp(0., 1.), (at.y / r.rect.height()).clamp(0., 1.)))
}

/// The triangles between vertices added row by row.
fn grid(mesh: &mut egui::Mesh, columns: u32, rows: u32) {
    let wide = columns + 1;
    for at in (0..rows).flat_map(|r| (0..columns).map(move |c| r * wide + c)) {
        mesh.add_triangle(at, at + 1, at + wide);
        mesh.add_triangle(at + 1, at + wide, at + wide + 1);
    }
}

/// What the client is called where no name is chosen.
fn server_name(here: &Here) -> String {
    here.conn.name().and_then(|n| n.split(':').next().map(str::to_string)).unwrap_or_default()
}

fn texture(ctx: &egui::Context, image: egui::ColorImage) -> TextureHandle {
    ctx.load_texture("web-client-picture", image, egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear)))
}

/// A label with what it is of, on the same edges in every group.
fn form(ui: &mut egui::Ui, label: &str, high: f32, content: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), high), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_height(high);
        ui.allocate_ui_with_layout(egui::vec2(92., style::CONTROL), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(92.);
            widgets::quiet(ui, label);
        });
        ui.spacing_mut().item_spacing.x = 8.;
        ui.add_space(4.);
        content(ui);
    });
}

fn line(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.), Sense::hover());
    ui.painter().hline(rect.x_range(), rect.center().y, style::line(ui.visuals()));
}

/// A theme as a small home page with its name below.
fn tile(ui: &mut egui::Ui, theme: Theme, chosen: bool) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(egui::vec2(92., 74.), Sense::click());
    let name = theme_name(theme);
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, chosen, &name));
    let page = rect.with_max_y(rect.top() + 50.);
    let c = theme.colors(false);
    let p = ui.painter();
    let part = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(page.min + egui::vec2(x, y), egui::vec2(w, h));
    p.rect_filled(page, 3., c.background);
    p.rect_filled(part(0., 7., 13., 43.), egui::CornerRadius { sw: 3, ..Default::default() }, Color32::from_black_alpha(51));
    p.rect_filled(part(0., 0., 92., 7.), egui::CornerRadius { nw: 3, ne: 3, ..Default::default() }, c.bar);
    for y in [11., 20., 29.] {
        p.rect_filled(part(3.5, y, 6., 6.), 1., c.icons);
    }
    for x in [19., 36., 53., 70.] {
        p.rect_filled(part(x, 11., 13., 17.), 0., Color32::WHITE);
    }
    p.rect_filled(part(19., 33., 31., 13.), 1.5, Color32::WHITE);
    p.rect_filled(part(54., 33., 29., 13.), 1.5, Color32::WHITE);
    p.rect_filled(part(58., 38., 16., 3.), 1., c.accent);
    let ring = if chosen || r.has_focus() { egui::Stroke::new(3., style::accent_fill(ui.visuals())) } else { style::field_stroke(ui.visuals()) };
    p.rect_stroke(page, 3., ring, egui::StrokeKind::Outside);
    let font = style::text_font(style::BODY, chosen);
    p.text(egui::pos2(rect.center().x, rect.bottom()), egui::Align2::CENTER_BOTTOM, name, font, ui.visuals().text_color());
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changing_one_color_of_a_ready_theme_makes_it_a_theme_of_its_own() {
        let red = Color32::from_rgb(200, 0, 0);
        let t = with(Theme::Teal, 6, red);
        assert_eq!(t.colors(false), Theme::Teal.colors(false));
        assert_eq!(t.colors(true), Colors { accent: red, ..Theme::Teal.colors(true) });
    }
}
