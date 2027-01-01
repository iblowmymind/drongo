//! The look every window shares (but for the font, the same as Dunnock's): fonts, type sizes, spacing, corner radii
//! and the colours of the light and the dark theme. Set once on the
//! context, so each window and dialog inherits it.
//!
//! Spacing is on a 4-point grid: 4 within a control, 8 between controls,
//! 12 inside a panel or a group and between groups, 16 around a page.
//!
//! Type is Source Sans 3: 11.7 small and 13.3 body in Regular, names and what
//! a row is read for in Medium and the strong colour, 18 page titles in
//! SemiBold; values in the text colour, labels in the secondary colour,
//! disabled controls fainter still. Figures and terminals are in Hack, and
//! plain text that is read is in the computer's own monospaced font (`fixed`).
use eframe::egui::{
    epaint::text::{FontInsert, FontPriority, InsertFontFamily},
    self, Color32, CornerRadius, FontFamily, FontId, Margin, Shadow, Stroke, TextStyle,
    style::{WidgetVisuals, Widgets},
};

/// Space between a control and the next, and between a label and its control.
pub const GAP: f32 = 8.;
/// The margin inside panels, cards and dialogs.
pub const PAD: f32 = 12.;
/// The margin of a page, and the space between its sections.
pub const SECTION: f32 = 16.;
/// Corner radius of buttons and fields.
pub const RADIUS: u8 = 3;
/// Corner radius of menus and dialogs.
pub const CARD_RADIUS: u8 = 5;
/// The sizes of notes and headings of columns, and of everything else.
pub const SMALL: f32 = 11.7;
pub const BODY: f32 = 13.3;
/// The size of a page's title.
pub const TITLE: f32 = 18.;
/// The least height of anything that can be clicked.
pub const CONTROL: f32 = 24.;

/// The faces of the text, of names and of titles: Source Sans 3 in three
/// weights (`fonts/text-LICENSE.txt`). Each is a family of its own
/// name, so that inside another application they can stand beside that
/// one's faces and change nothing of its.
const TEXT_FACE: &str = "manager text";
const STRONG: &str = "manager strong";
const TITLE_FACE: &str = "manager title";
const FACES: [(&str, &[u8]); 3] = [
    (TEXT_FACE, include_bytes!("fonts/text-Regular.ttf")),
    (STRONG, include_bytes!("fonts/text-Medium.ttf")),
    (TITLE_FACE, include_bytes!("fonts/text-SemiBold.ttf")),
];
/// The face of the keyboard symbols (`fonts/LICENSE.txt`).
const SYMBOLS: &str = "manager symbols";

pub(super) fn family(name: &str) -> FontFamily {
    FontFamily::Name(name.into())
}
/// The text style of strong body text (`widgets::strong`).
pub fn strong_style() -> TextStyle {
    TextStyle::Name(STRONG.into())
}

/// The face of titles at another size.
pub fn title_font(size: f32) -> FontId {
    FontId::new(size, family(TITLE_FACE))
}

/// The faces of text and of strong text at another size.
pub fn text_font(size: f32, strong: bool) -> FontId {
    FontId::new(size, family(if strong { STRONG } else { TEXT_FACE }))
}

/// The font of strong body text, for text painted by hand.
pub fn strong_font(ui: &egui::Ui) -> FontId {
    let styles = &ui.style().text_styles;
    styles.get(&strong_style()).or_else(|| styles.get(&TextStyle::Body)).cloned().unwrap_or_default()
}

/// Install the fonts and both themes. Call once, when the application starts.
pub fn install(ctx: &egui::Context) {
    for font in fonts(true) {
        ctx.add_font(font);
    }
    super::fixed::install(ctx);
    ctx.set_style_of(egui::Theme::Light, style(false));
    ctx.set_style_of(egui::Theme::Dark, style(true));
}

/// The manager's faces and what stands in for the characters they lack:
/// egui's own faces, then the keyboard's symbols (⇧ ⌥ ⌃ and the like, for
/// shortcuts). `own` is whether the application is the manager itself, so
/// that text of no particular style and monospaced text have them too.
fn fonts(own: bool) -> Vec<FontInsert> {
    let at = |family, priority| InsertFontFamily { family, priority };
    let mut all: Vec<FontInsert> = FACES
        .iter()
        .map(|(name, bytes)| {
            let mut families = vec![at(family(name), FontPriority::Highest)];
            if own && *name == TEXT_FACE {
                families.push(at(FontFamily::Proportional, FontPriority::Highest));
            }
            FontInsert::new(name, egui::FontData::from_static(bytes), families)
        })
        .collect();
    let mut spare = egui::FontDefinitions::default();
    let ours = || FACES.iter().map(|(name, _)| at(family(name), FontPriority::Lowest));
    for name in spare.families.remove(&FontFamily::Proportional).unwrap_or_default() {
        if let Some(data) = spare.font_data.remove(&name) {
            all.push(FontInsert::new(&format!("manager {name}"), (*data).clone(), ours().collect()));
        }
    }
    let mut families: Vec<InsertFontFamily> = ours().collect();
    if own {
        families.extend([FontFamily::Proportional, FontFamily::Monospace].map(|f| at(f, FontPriority::Lowest)));
    }
    all.push(FontInsert::new(SYMBOLS, egui::FontData::from_static(include_bytes!("fonts/symbols.ttf")), families));
    all
}

/// The look of the application the manager is drawn inside, put aside
/// while the manager draws with its own.
pub struct HostLook {
    light: std::sync::Arc<egui::Style>,
    dark: std::sync::Arc<egui::Style>,
}

/// Put the manager's look on `root` and on the popups and dialogs opened
/// until `restore`. None while its fonts are not there yet, which is at
/// most until the next frame.
pub fn borrow(root: &mut egui::Ui) -> Option<HostLook> {
    let ctx = root.ctx().clone();
    let ready = ctx.fonts(|f| FACES.iter().all(|(name, _)| f.definitions().families.contains_key(&family(name))));
    if !ready {
        for font in fonts(false) {
            ctx.add_font(font);
        }
        super::fixed::install(&ctx);
        ctx.request_repaint();
        return None;
    }
    let host = HostLook { light: ctx.style_of(egui::Theme::Light), dark: ctx.style_of(egui::Theme::Dark) };
    ctx.set_style_of(egui::Theme::Light, style(false));
    ctx.set_style_of(egui::Theme::Dark, style(true));
    root.set_style(ctx.global_style());
    Some(host)
}

impl HostLook {
    pub fn restore(self, ctx: &egui::Context) {
        ctx.set_style_of(egui::Theme::Light, self.light);
        ctx.set_style_of(egui::Theme::Dark, self.dark);
    }
}

/// One theme's colours.  The page is where things are read and typed;
/// what heads or commands it (table headings, toolbars, panel titles) is
/// a tone off it, and what surrounds it (sidebar, menu and status bars)
/// another.  Lines, not space, part one area from the next.
#[derive(Clone, Copy)]
struct Palette {
    /// The sidebar, the menu bar and the status bar.
    chrome: Color32,
    /// Table headings, toolbars and the titles of panels.
    head: Color32,
    page: Color32,
    /// Dialogs and menus, which float over either.
    raised: Color32,
    /// Text fields.
    well: Color32,
    /// Between the rows of a table; between areas.
    hairline: Color32,
    line: Color32,
    /// Titles and names; values; labels.
    strong: Color32,
    text: Color32,
    secondary: Color32,
    /// Buttons, checkbox and radio wells: resting, under the pointer,
    /// pressed; then the outline of those and of fields.
    key: [Color32; 3],
    edge: [Color32; 3],
    /// Selected rows and selected text, and the text on them.
    selection: Color32,
    on_selection: Color32,
    /// Links, the focus ring and a graph's first line; the fill of the
    /// default button; a graph's second line.
    accent: Color32,
    accent_fill: Color32,
    second: Color32,
    /// Started, done; words that warn; failed, down.
    ok: Color32,
    warn: Color32,
    error: Color32,
    /// The lamp of something in trouble that still works.
    amber: Color32,
    shadow: u8,
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// The fill of a button that deletes something, under white text.
pub const DESTRUCTIVE: Color32 = rgb(0xD1323A);

const LIGHT: Palette = Palette {
    chrome: rgb(0xE9EBEE),
    head: rgb(0xF2F3F5),
    page: rgb(0xFFFFFF),
    raised: rgb(0xFFFFFF),
    well: rgb(0xFFFFFF),
    hairline: rgb(0xECEEF1),
    line: rgb(0xC9CDD3),
    strong: rgb(0x1F2328),
    text: rgb(0x1F2328),
    secondary: rgb(0x59616B),
    key: [rgb(0xFBFBFC), rgb(0xF2F3F5), rgb(0xE1E4E9)],
    edge: [rgb(0xAEB4BD), rgb(0x1A56A8), rgb(0x1A56A8)],
    selection: rgb(0xCFE0F6),
    on_selection: rgb(0x1F2328),
    accent: rgb(0x1A56A8),
    accent_fill: rgb(0x1A56A8),
    second: rgb(0xC06A00),
    ok: rgb(0x1F8A4C),
    warn: rgb(0x8F4F00),
    error: rgb(0xB42318),
    amber: rgb(0xD98A00),
    shadow: 36,
};
const DARK: Palette = Palette {
    chrome: rgb(0x26292E),
    head: rgb(0x2B2E34),
    page: rgb(0x1B1D21),
    raised: rgb(0x26292E),
    well: rgb(0x1B1D21),
    hairline: rgb(0x292C31),
    line: rgb(0x42464E),
    strong: rgb(0xDDE0E4),
    text: rgb(0xDDE0E4),
    secondary: rgb(0xA2A9B3),
    key: [rgb(0x32363D), rgb(0x3A3F47), rgb(0x464C56)],
    edge: [rgb(0x5D636D), rgb(0x7FB0F5), rgb(0x7FB0F5)],
    selection: rgb(0x27466F),
    on_selection: rgb(0xDDE0E4),
    accent: rgb(0x7FB0F5),
    accent_fill: rgb(0x2F67B5),
    second: rgb(0xE59A3C),
    ok: rgb(0x4CC27F),
    warn: rgb(0xF0B45A),
    error: rgb(0xFF8F84),
    amber: rgb(0xF0A92E),
    shadow: 110,
};

fn palette(dark: bool) -> Palette {
    let base = if dark { DARK } else { LIGHT };
    let tints = TINTS.read().map_or(Tints::default(), |t| *t);
    match if dark { tints.dark } else { tints.light } {
        Some(t) => Palette { edge: [base.edge[0], t.accent, t.accent], accent: t.accent, accent_fill: t.fill, selection: t.selection, ..base },
        None => base,
    }
}

/// The colours a program built of these parts takes for its own in place
/// of the blue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tint {
    /// Links, the focus ring.
    pub accent: Color32,
    /// The default button, under white text.
    pub fill: Color32,
    /// Selected rows, under the usual text.
    pub selection: Color32,
}

/// The tint of either theme; none is the manager's own look.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tints {
    pub light: Option<Tint>,
    pub dark: Option<Tint>,
}

static TINTS: std::sync::RwLock<Tints> = std::sync::RwLock::new(Tints { light: None, dark: None });

/// Take `tints` from now on, everywhere in this program.  The manager
/// never does: it looks the same for every server.
pub fn tint(ctx: &egui::Context, tints: Tints) {
    if let Ok(mut t) = TINTS.write() {
        *t = tints;
    }
    ctx.set_style_of(egui::Theme::Light, style(false));
    ctx.set_style_of(egui::Theme::Dark, style(true));
}

/// The fill of the default button.
pub fn accent_fill(visuals: &egui::Visuals) -> Color32 {
    palette(visuals.dark_mode).accent_fill
}
/// The colour of the focus ring and of a drop target's outline.
pub fn accent(visuals: &egui::Visuals) -> Color32 {
    palette(visuals.dark_mode).accent
}
/// The background of what a window is about, a step off the toolbars and
/// sidebars around it.
pub fn page_fill(visuals: &egui::Visuals) -> Color32 {
    palette(visuals.dark_mode).page
}
/// The band of a table's headings, a toolbar or a panel's title.
pub fn head_fill(visuals: &egui::Visuals) -> Color32 {
    palette(visuals.dark_mode).head
}
/// The sidebar and the bars around the page.
pub fn chrome_fill(visuals: &egui::Visuals) -> Color32 {
    palette(visuals.dark_mode).chrome
}
/// The line between the rows of a table.
pub fn hairline(visuals: &egui::Visuals) -> Stroke {
    Stroke::new(1.0_f32, palette(visuals.dark_mode).hairline)
}
/// A separator between areas.
pub fn line(visuals: &egui::Visuals) -> Stroke {
    Stroke::new(1.0_f32, palette(visuals.dark_mode).line)
}
/// The outline of a field or a list.
pub fn field_stroke(visuals: &egui::Visuals) -> Stroke {
    Stroke::new(1.0_f32, palette(visuals.dark_mode).edge[0])
}
/// The fill of a field or a list of rows.
pub fn field_fill(visuals: &egui::Visuals) -> Color32 {
    palette(visuals.dark_mode).well
}
/// The colour of labels and notes: quieter than values, and still plainly
/// darker than a disabled control (egui's weak colour).
pub fn secondary(visuals: &egui::Visuals) -> Color32 {
    palette(visuals.dark_mode).secondary
}
/// Online, done.
pub fn ok(visuals: &egui::Visuals) -> Color32 {
    palette(visuals.dark_mode).ok
}
/// Needs attention.
pub fn warn(visuals: &egui::Visuals) -> Color32 {
    palette(visuals.dark_mode).warn
}
/// Failed, down.
pub fn error(visuals: &egui::Visuals) -> Color32 {
    palette(visuals.dark_mode).error
}
/// The lamp of something that is up but not quite well: amber.
pub fn amber(visuals: &egui::Visuals) -> Color32 {
    palette(visuals.dark_mode).amber
}
/// An alarm's colour, by severity.
pub fn severity(visuals: &egui::Visuals, s: crate::alarms::Severity) -> Color32 {
    use crate::alarms::Severity;
    match s {
        Severity::Critical | Severity::Major => error(visuals),
        Severity::Minor => amber(visuals),
        Severity::Warning => warn(visuals),
    }
}
/// The colour of a graph's line, by series number.
pub fn series(visuals: &egui::Visuals, n: usize) -> Color32 {
    let p = palette(visuals.dark_mode);
    let all = [p.accent, p.second, p.ok, p.error, p.amber];
    all.get(n % all.len()).copied().unwrap_or(p.accent)
}

/// Follow the system's theme, or hold one.
pub fn set_appearance(ctx: &egui::Context, appearance: crate::saved::Appearance) {
    use crate::saved::Appearance;
    let wanted = match appearance {
        Appearance::System => egui::ThemePreference::System,
        Appearance::Light => egui::ThemePreference::Light,
        Appearance::Dark => egui::ThemePreference::Dark,
    };
    if ctx.options(|o| o.theme_preference) != wanted {
        ctx.set_theme(wanted);
    }
}

fn style(dark: bool) -> egui::Style {
    let p = palette(dark);
    let mut style = egui::Style {
        text_styles: [
        (TextStyle::Small, FontId::new(SMALL, family(TEXT_FACE))),
        (TextStyle::Body, FontId::new(BODY, family(TEXT_FACE))),
        (
            TextStyle::Button,
            FontId::new(BODY, family(TEXT_FACE)),
        ),
        (TextStyle::Heading, FontId::new(TITLE, family(TITLE_FACE))),
        (strong_style(), FontId::new(BODY, family(STRONG))),
        (
            TextStyle::Monospace,
            FontId::new(12., FontFamily::Monospace),
        ),
    ]
    .into(),
        ..egui::Style::default()
    };
    let spacing = &mut style.spacing;
    spacing.item_spacing = egui::vec2(GAP, 6.);
    spacing.button_padding = egui::vec2(9., 3.);
    spacing.interact_size = egui::vec2(40., CONTROL);
    spacing.window_margin = Margin::same(14);
    spacing.menu_margin = Margin::same(6);
    spacing.indent = 20.;
    spacing.icon_width = 16.;
    spacing.icon_width_inner = 9.;
    spacing.icon_spacing = 6.;
    spacing.combo_width = 120.;
    spacing.slider_width = 160.;
    spacing.slider_rail_height = 4.;
    spacing.text_edit_width = 260.;
    spacing.tooltip_width = 320.;
    spacing.menu_width = 220.;
    // Scroll bars lie over the content and show while it is scrolled or
    // the pointer is near, so a page keeps its width when it grows.
    spacing.scroll = egui::style::ScrollStyle::floating();
    spacing.scroll.bar_width = 8.;

    let radius = CornerRadius::same(RADIUS);
    let widget = |fill: Color32, well: Color32, edge: Color32, text: Color32| WidgetVisuals {
        bg_fill: well,
        weak_bg_fill: fill,
        bg_stroke: Stroke::new(1.0_f32, edge),
        corner_radius: radius,
        fg_stroke: Stroke::new(1.0_f32, text),
        expansion: 0.,
    };
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.widgets = Widgets {
        noninteractive: WidgetVisuals {
            // Disabled controls and weak text fade towards this.
            bg_fill: p.page,
            weak_bg_fill: p.page,
            bg_stroke: Stroke::new(1.0_f32, p.line),
            corner_radius: radius,
            fg_stroke: Stroke::new(1.0_f32, p.text),
            expansion: 0.,
        },
        inactive: widget(p.key[0], p.key[0], p.edge[0], p.text),
        hovered: widget(p.key[1], p.key[1], p.edge[1], p.strong),
        active: widget(p.key[2], p.key[2], p.edge[2], p.strong),
        open: widget(p.key[1], p.key[1], p.edge[1], p.strong),
    };
    visuals.selection.bg_fill = p.selection;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.on_selection);
    visuals.hyperlink_color = p.accent;
    visuals.faint_bg_color = p.head;
    visuals.extreme_bg_color = p.well;
    visuals.code_bg_color = p.key[0];
    visuals.warn_fg_color = p.warn;
    visuals.error_fg_color = p.error;
    visuals.panel_fill = p.chrome;
    visuals.window_fill = p.raised;
    visuals.window_stroke = Stroke::new(1.0_f32, p.line);
    visuals.window_corner_radius = CornerRadius::same(10);
    visuals.menu_corner_radius = CornerRadius::same(CARD_RADIUS);
    visuals.window_highlight_topmost = false;
    visuals.window_shadow = Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(p.shadow),
    };
    visuals.popup_shadow = Shadow {
        offset: [0, 4],
        blur: 14,
        spread: 0,
        color: Color32::from_black_alpha(p.shadow),
    };
    visuals.indent_has_left_vline = false;
    visuals.collapsing_header_frame = false;
    visuals.slider_trailing_fill = true;
    visuals.striped = false;
    style.visuals = visuals;
    style
}

#[cfg(test)]
mod tests {
    use eframe::egui;
    /// The shortcuts' modifier symbols (macOS's: ⇧ ⌥ ⌃ ⌘) have glyphs in
    /// every face, egui's own kept: none draws as an empty box.
    #[test]
    fn every_face_draws_the_symbols_and_punctuation_the_manager_shows() {
        let ctx = egui::Context::default();
        super::install(&ctx);
        // The first frame uploads the font atlas; drop that unapplied.
        ctx.run_ui(Default::default(), |_| {}).textures_delta.clear();
        for family in [
            egui::FontFamily::Proportional,
            egui::FontFamily::Monospace,
            super::family(super::TEXT_FACE),
            super::family(super::STRONG),
            super::family(super::TITLE_FACE),
        ] {
            let font = egui::FontId::new(super::BODY, family);
            for c in "⇧⌥⌃⏎⌫".chars() {
                assert!(ctx.fonts_mut(|f| f.has_glyphs(&font, &c.to_string())), "{font:?} {c}");
            }
            // The punctuation the manager's own text uses.
            for c in "›…·—•→".chars() {
                assert!(ctx.fonts_mut(|f| f.has_glyphs(&font, &c.to_string())), "{font:?} {c}");
            }
        }
    }

    #[test]
    fn numbers_under_each_other_line_up_as_every_digit_is_as_wide() {
        let ctx = egui::Context::default();
        super::install(&ctx);
        ctx.run_ui(Default::default(), |_| {}).textures_delta.clear();
        for face in [super::TEXT_FACE, super::STRONG, super::TITLE_FACE] {
            let font = egui::FontId::new(super::BODY, super::family(face));
            let widths: Vec<f32> = ('0'..='9').map(|c| ctx.fonts_mut(|f| f.glyph_width(&font, c))).collect();
            assert!(widths.iter().all(|w| (w - widths[0]).abs() < 0.01), "{face}: {widths:?}");
        }
    }

    #[test]
    fn a_program_the_manager_is_inside_keeps_its_own_fonts_and_look() {
        let ctx = egui::Context::default();
        let proportional = |ctx: &egui::Context| ctx.fonts(|f| f.definitions().families.get(&egui::FontFamily::Proportional).cloned());
        ctx.run_ui(Default::default(), |_| {}).textures_delta.clear();
        let (faces, look) = (proportional(&ctx), ctx.style_of(egui::Theme::Dark));
        let mut drew = 0;
        for _ in 0..3 {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                if let Some(host) = super::borrow(ui) {
                    drew += 1;
                    assert_eq!(ui.style().text_styles[&egui::TextStyle::Body].family, super::family(super::TEXT_FACE));
                    ui.label("Clearinghouse");
                    host.restore(ui.ctx());
                }
            });
            out.textures_delta.clear();
        }
        assert!(drew >= 2, "the manager waits at most a frame for its fonts");
        assert_eq!(proportional(&ctx), faces);
        assert_eq!(ctx.style_of(egui::Theme::Dark), look);
    }
}
