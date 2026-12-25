//! The web client's name and colors, as the server's managers chose them
//! (`src/client/store.rs` in Drongo keeps the choice).  The client is drawn
//! with them, and the Web Client page shows them; the manager's own look
//! never changes.  Four colors are
//! chosen for each of light and dark: the bar, the background, the accent
//! and the icons.  Everything else follows from them, the color of text on
//! them too, so that no choice makes a word unreadable.

use super::style::{self, Tint, Tints};
use eframe::egui::{self, Color32};
use serde::Deserialize;

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colors {
    pub bar: Color32,
    pub background: Color32,
    pub accent: Color32,
    pub icons: Color32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Default,
    Gray,
    Teal,
    Green,
    Plum,
    Brick,
    Own { light: Colors, dark: Colors },
}

const fn colors(bar: u32, background: u32, accent: u32, icons: u32) -> Colors {
    Colors { bar: rgb(bar), background: rgb(background), accent: rgb(accent), icons: rgb(icons) }
}

impl Colors {
    /// The four in the order they are listed.
    pub fn all(self) -> [Color32; 4] {
        [self.bar, self.background, self.accent, self.icons]
    }

    pub fn of([bar, background, accent, icons]: [Color32; 4]) -> Colors {
        Colors { bar, background, accent, icons }
    }
}

/// `#1A56A8`.
pub fn hex(c: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

pub fn parse_hex(text: &str) -> Option<Color32> {
    let digits = text.trim().trim_start_matches('#');
    (digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit())).then(|| u32::from_str_radix(digits, 16).ok().map(rgb))?
}

impl Theme {
    pub const READY: [Theme; 6] = [Theme::Default, Theme::Gray, Theme::Teal, Theme::Green, Theme::Plum, Theme::Brick];

    pub fn colors(self, dark: bool) -> Colors {
        let (l, d) = match self {
            Theme::Default => (colors(0xE9EBEE, 0x3F6FAE, 0x1A56A8, 0xFFFFFF), colors(0x26292E, 0x16202E, 0x2F67B5, 0xE6E9ED)),
            Theme::Gray => (colors(0x33383F, 0x6A737E, 0x3A424D, 0xFFFFFF), colors(0x1E2126, 0x33383F, 0x6B7685, 0xE6E9ED)),
            Theme::Teal => (colors(0x0B4F55, 0x2F7F84, 0x0B6A70, 0xF6FFFD), colors(0x083A3F, 0x0F2D30, 0x17858C, 0xE0EFED)),
            Theme::Green => (colors(0x1D4D33, 0x4B7F5F, 0x1F6B43, 0xFBFFF8), colors(0x143524, 0x13261B, 0x2C8557, 0xE5EEE4)),
            Theme::Plum => (colors(0x4A2A5C, 0x7E5C93, 0x6A3D86, 0xFFFBFF), colors(0x321D3F, 0x241A2B, 0x8A57A8, 0xECE4EF)),
            Theme::Brick => (colors(0x7A2A1C, 0xA9604F, 0xA03A26, 0xFFFBF6), colors(0x4F1C13, 0x2B1814, 0xC2563F, 0xF0E6DF)),
            Theme::Own { light, dark } => (light, dark),
        };
        if dark { d } else { l }
    }

    /// As the server takes it.
    pub fn json(self) -> serde_json::Value {
        let own = |c: Colors| serde_json::json!({"bar": hex(c.bar), "background": hex(c.background), "accent": hex(c.accent), "icons": hex(c.icons)});
        match self {
            Theme::Default => "default".into(),
            Theme::Gray => "gray".into(),
            Theme::Teal => "teal".into(),
            Theme::Green => "green".into(),
            Theme::Plum => "plum".into(),
            Theme::Brick => "brick".into(),
            Theme::Own { light, dark } => serde_json::json!({"light": own(light), "dark": own(dark)}),
        }
    }

    pub fn parse(v: &serde_json::Value) -> Option<Theme> {
        let own = |key: &str| -> Option<Colors> {
            let color = |k: &str| parse_hex(v.get(key)?.get(k)?.as_str()?);
            Some(Colors { bar: color("bar")?, background: color("background")?, accent: color("accent")?, icons: color("icons")? })
        };
        match v.as_str() {
            Some("default") => Some(Theme::Default),
            Some("gray") => Some(Theme::Gray),
            Some("teal") => Some(Theme::Teal),
            Some("green") => Some(Theme::Green),
            Some("plum") => Some(Theme::Plum),
            Some("brick") => Some(Theme::Brick),
            Some(_) => None,
            None => Some(Theme::Own { light: own("light")?, dark: own("dark")? }),
        }
    }
}

/// What the log on page is told (`appearance` in Drongo's `client::api`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Brand {
    pub name: String,
    pub theme: Theme,
    /// A stamp that changes with the picture; None where there is none.
    pub logo: Option<String>,
    pub background: Option<String>,
}

impl<'de> Deserialize<'de> for Brand {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Brand, D::Error> {
        #[derive(Deserialize)]
        struct Raw {
            name: String,
            theme: serde_json::Value,
            logo: Option<String>,
            background: Option<String>,
        }
        let r = Raw::deserialize(d)?;
        Ok(Brand { name: r.name, theme: Theme::parse(&r.theme).unwrap_or_default(), logo: r.logo, background: r.background })
    }
}

/// `a` with `t` of `b` in it.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let one = |x: u8, y: u8| (f32::from(x) * (1. - t) + f32::from(y) * t).round() as u8;
    Color32::from_rgb(one(a.r(), b.r()), one(a.g(), b.g()), one(a.b(), b.b()))
}

/// How light a color is to the eye, 0 to 1 (WCAG's relative luminance).
fn luminance(c: Color32) -> f32 {
    let one = |v: u8| {
        let v = f32::from(v) / 255.;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * one(c.r()) + 0.7152 * one(c.g()) + 0.0722 * one(c.b())
}

/// The contrast of two colors, 1 to 21.
fn contrast(a: Color32, b: Color32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// White on `ground` where it can be read, as on the ready themes; else
/// the page's ink, and black where even that is too pale.
pub fn text_on(ground: Color32) -> Color32 {
    [Color32::WHITE, rgb(0x1F2328)].into_iter().find(|c| contrast(*c, ground) >= 4.5).unwrap_or(Color32::BLACK)
}

/// `color` moved towards `to` until it can be told from `ground` by
/// `least`.
fn readable(color: Color32, ground: Color32, to: Color32, least: f32) -> Color32 {
    (0..=10u8).map(|n| mix(color, to, f32::from(n) / 10.)).find(|c| contrast(*c, ground) >= least).unwrap_or(to)
}

/// The colors a page is drawn with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub dark: bool,
    /// The bar at the top and the words on it.
    pub bar: Color32,
    pub on_bar: Color32,
    /// The line under it.
    pub bar_line: Color32,
    /// Behind the home and the log on page: from one corner to the other.
    pub ground: [Color32; 2],
    /// The words on the home page's.
    pub on_ground: Color32,
    pub accent: Color32,
    /// The tile of the client's own icons.
    pub tile: Color32,
    /// The paper of the Xerox icons.
    pub paper: Color32,
    /// Behind icons and pages.
    pub desk: Color32,
}

impl Look {
    pub fn new(theme: Theme, visuals: &egui::Visuals) -> Look {
        let dark = visuals.dark_mode;
        let c = theme.colors(dark);
        let ground = match (theme, dark) {
            (Theme::Default, false) => [rgb(0x3A72B8), rgb(0x163A6B)],
            (Theme::Default, true) => [rgb(0x1D2F47), rgb(0x0E1622)],
            (Theme::Gray | Theme::Teal | Theme::Green | Theme::Plum | Theme::Brick | Theme::Own { .. }, _) => [mix(c.background, Color32::WHITE, 0.06), mix(c.background, Color32::BLACK, 0.42)],
        };
        let plain = theme == Theme::Default;
        let bar = if plain { style::chrome_fill(visuals) } else { c.bar };
        Look {
            dark,
            bar,
            on_bar: if plain { visuals.strong_text_color() } else { text_on(bar) },
            bar_line: if plain { style::line(visuals).color } else { bar },
            ground,
            on_ground: text_on(c.background),
            accent: c.accent,
            tile: c.icons,
            paper: c.icons,
            desk: desk(visuals),
        }
    }
}

/// Behind icons and pages.
pub fn desk(visuals: &egui::Visuals) -> Color32 {
    if visuals.dark_mode { rgb(0x15171A) } else { rgb(0xE1E4E9) }
}

/// The ground of the log on and the home page: its colors from the top left
/// out.
pub fn ground(painter: &egui::Painter, look: &Look, rect: egui::Rect) {
    const COLUMNS: u32 = 32;
    const ROWS: u32 = 20;
    let [from, to] = look.ground;
    let mut mesh = egui::Mesh::default();
    for r in 0..=ROWS {
        for c in 0..=COLUMNS {
            let (x, y) = (c as f32 / COLUMNS as f32, r as f32 / ROWS as f32);
            let t = ((x - 0.12) / 1.2).hypot(y / 1.3).min(1.);
            mesh.colored_vertex(rect.min + egui::vec2(x * rect.width(), y * rect.height()), mix(from, to, t));
        }
    }
    let wide = COLUMNS + 1;
    for at in (0..ROWS).flat_map(|r| (0..COLUMNS).map(move |c| r * wide + c)) {
        mesh.add_triangle(at, at + 1, at + wide);
        mesh.add_triangle(at + 1, at + wide, at + wide + 1);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// The brand's picture over all of `rect`; what does not fit is cut evenly.
pub fn cover(painter: &egui::Painter, look: &Look, picture: &egui::TextureHandle, rect: egui::Rect) {
    let size = picture.size_vec2();
    let k = (rect.width() / size.x).max(rect.height() / size.y);
    let part = egui::vec2(rect.width() / (size.x * k), rect.height() / (size.y * k));
    painter.image(picture.id(), rect, egui::Rect::from_center_size(egui::pos2(0.5, 0.5), part), Color32::WHITE);
    if look.dark {
        painter.rect_filled(rect, 0., Color32::from_rgba_unmultiplied(8, 10, 20, 115));
    }
}

/// The controls' tints for a theme.
pub fn tints(theme: Theme) -> Tints {
    if theme == Theme::Default {
        return Tints::default();
    }
    let of = |dark: bool| {
        let c = theme.colors(dark).accent;
        // White stands on the fill, and the accent on the page.
        let fill = readable(c, Color32::WHITE, Color32::BLACK, 4.5);
        let (page, text) = if dark { (rgb(0x1B1D21), Color32::WHITE) } else { (Color32::WHITE, Color32::BLACK) };
        let accent = if dark { mix(c, Color32::WHITE, 0.35) } else { c };
        let selection = if dark { mix(c, page, 0.5) } else { mix(c, Color32::WHITE, 0.82) };
        // Rows are read on it: it stays near the page.
        let selection = readable(selection, if dark { rgb(0xDDE0E4) } else { rgb(0x1F2328) }, page, 7.);
        Some(Tint { accent: readable(accent, page, text, 4.5), fill, selection })
    };
    Tints { light: of(false), dark: of(true) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every ready theme and the worst colors anyone can choose.
    fn all() -> Vec<Theme> {
        let own = |c: Color32| Theme::Own { light: Colors { bar: c, background: c, accent: c, icons: c }, dark: Colors { bar: c, background: c, accent: c, icons: c } };
        Theme::READY.into_iter().chain([0x000000, 0xFFFFFF, 0xFFFF00, 0x00FF00, 0x808080, 0x0000FF].map(|h| own(rgb(h)))).collect()
    }

    #[test]
    fn words_can_be_read_on_whatever_colors_are_chosen() {
        for theme in all() {
            for (visuals, tint) in [(egui::Visuals::light(), tints(theme).light), (egui::Visuals::dark(), tints(theme).dark)] {
                let look = Look::new(theme, &visuals);
                assert!(contrast(look.on_ground, theme.colors(visuals.dark_mode).background) >= 4.5, "{theme:?}: the home page");
                if theme != Theme::Default {
                    assert!(contrast(look.bar, look.on_bar) >= 4.5, "{theme:?}: the bar");
                }
                let Some(t) = tint else { continue };
                let (page, text) = if visuals.dark_mode { (rgb(0x1B1D21), rgb(0xDDE0E4)) } else { (Color32::WHITE, rgb(0x1F2328)) };
                assert!(contrast(t.fill, Color32::WHITE) >= 4.5, "{theme:?}: a button");
                assert!(contrast(t.accent, page) >= 4.5, "{theme:?}: a link");
                assert!(contrast(t.selection, text) >= 7., "{theme:?}: a chosen row");
            }
        }
    }

    #[test]
    fn every_ready_theme_has_white_words_on_its_home_page() {
        for theme in Theme::READY {
            for v in [egui::Visuals::light(), egui::Visuals::dark()] {
                assert_eq!(Look::new(theme, &v).on_ground, Color32::WHITE, "{theme:?}");
            }
        }
    }

    #[test]
    fn the_server_and_the_client_have_the_same_ready_themes() {
        for t in all() {
            let v = serde_json::json!({"name": "", "theme": t.json()});
            assert!(drongo::client::store::Appearance::parse(&v).is_ok(), "{v}");
            assert_eq!(Theme::parse(&v["theme"]), Some(t));
        }
        assert_eq!(serde_json::from_value::<Brand>(serde_json::json!({"name": "A", "theme": "tartan", "logo": null, "background": null})).unwrap().theme, Theme::Default);
    }
}
