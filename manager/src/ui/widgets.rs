//! Building blocks the windows share, so that a sidebar, a section, a form
//! row or a dialog's buttons look and behave the same wherever they are.
use super::{
    icons::{self, Icon},
    style,
};
use eframe::egui::{self, Color32, RichText};

/// Strong text (names and the like): the strong colour and text style.
pub fn strong(ui: &egui::Ui, text: impl Into<String>) -> RichText {
    let text = RichText::new(text).color(ui.visuals().strong_text_color());
    // A context without the application's style (a unit test's) has no
    // strong text style.
    if ui.style().text_styles.contains_key(&style::strong_style()) {
        text.text_style(style::strong_style())
    } else {
        text
    }
}
/// A note under a control, in the secondary text colour, wrapped.
pub fn hint(ui: &mut egui::Ui, text: &str) {
    let color = style::secondary(ui.visuals());
    ui.add(egui::Label::new(RichText::new(text).color(color)).wrap());
}

/// Keep long commands readable and copy the original text without line wraps.
pub fn command(ui: &mut egui::Ui, command: &str) {
    list_well(ui, |ui| {
        ui.add(
            egui::Label::new(RichText::new(command).monospace())
                .wrap()
                .selectable(true),
        );
        ui.add_space(2.);
        if ui.small_button(t!("shared-copy-command")).clicked() {
            ui.ctx().copy_text(command.to_owned());
        }
    });
}

/// A bordered well inside a card, for editable tables and command blocks.
pub fn list_well<R>(ui: &mut egui::Ui, content: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(style::field_fill(ui.visuals()))
        .stroke(style::field_stroke(ui.visuals()))
        .corner_radius(style::RADIUS)
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            content(ui)
        })
        .inner
}

/// A problem with what was entered, in the destructive colour.
pub fn warning(ui: &mut egui::Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).color(style::DESTRUCTIVE)).wrap());
}
/// A label or a note in the secondary text colour: quieter than a value,
/// darker than a disabled control.
pub fn quiet(ui: &mut egui::Ui, text: impl Into<RichText>) -> egui::Response {
    let color = style::secondary(ui.visuals());
    ui.label(text.into().color(color))
}

/// A panel of things that belong together, under its title if it has one.
pub fn card<R>(ui: &mut egui::Ui, title: &str, content: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let inner = if title.is_empty() {
        egui::Frame::new()
            .stroke(style::line(ui.visuals()))
            .fill(style::page_fill(ui.visuals()))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                super::frame::padded(ui, content)
            })
            .inner
    } else {
        super::frame::panel(ui, title, |_| {}, |ui| super::frame::padded(ui, content))
    };
    ui.add_space(style::PAD - ui.spacing().item_spacing.y);
    inner
}
/// A hairline across a group, between two parts of it, with `space`
/// above and below.
pub fn divider(ui: &mut egui::Ui, space: f32) {
    let gap = ui.spacing().item_spacing.y;
    ui.add_space((space - gap).max(0.));
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.), egui::Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        style::hairline(ui.visuals()),
    );
    ui.add_space((space - gap).max(0.));
}

/// A form: labels in one column, their controls in the next, every row on
/// the same two edges. Add rows with `row`.
pub fn form<R>(
    ui: &mut egui::Ui,
    id: &str,
    content: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    egui::Grid::new(id)
        .num_columns(2)
        .spacing([style::PAD, style::GAP])
        .min_row_height(style::CONTROL)
        .show(ui, content)
        .inner
}
/// One row of a `form`.
pub fn row<R>(ui: &mut egui::Ui, label: &str, content: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.label(label);
    let inner = ui.horizontal(content).inner;
    ui.end_row();
    inner
}

/// The button a dialog confirms with: filled with the accent colour, or
/// with the error colour when it destroys something.
pub fn primary_button(ui: &egui::Ui, text: &str, destructive: bool) -> egui::Button<'static> {
    let fill = if destructive {
        style::DESTRUCTIVE
    } else {
        style::accent_fill(ui.visuals())
    };
    let mut text = RichText::new(text).color(Color32::WHITE);
    if ui.style().text_styles.contains_key(&style::strong_style()) {
        text = text.text_style(style::strong_style());
    }
    egui::Button::new(text)
        .fill(fill)
        .stroke(egui::Stroke::NONE)
        .min_size(egui::vec2(84., style::CONTROL))
}
/// A dialog's two buttons at the right, in the platform's order (the
/// confirming one last on macOS, first elsewhere). Some(true) when
/// confirmed, Some(false) when cancelled.
pub fn dialog_buttons(
    ui: &mut egui::Ui,
    confirm: &str,
    can_confirm: bool,
    destructive: bool,
) -> Option<bool> {
    // One row, however tall the space left is.
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), style::CONTROL),
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| dialog_buttons_here(ui, confirm, can_confirm, destructive),
    )
    .inner
}
/// Holds what is behind the dialog that `ui` is in until it is answered.
/// Escape cancels the topmost dialog, but first closes a menu open in it.
fn held_until_answered(ui: &egui::Ui) -> bool {
    let (ctx, layer) = (ui.ctx(), ui.layer_id());
    ctx.memory_mut(|m| m.set_modal_layer(layer));
    // The modal layer keeps the keys; this keeps the clicks.
    let behind = egui::Id::unique(("behind-dialog", layer));
    let area = egui::Area::new(behind).order(layer.order).fixed_pos(ctx.content_rect().min).constrain(false);
    let under = area.show(ctx, |ui| ui.allocate_response(ctx.content_rect().size(), egui::Sense::click_and_drag())).response.layer_id;
    ctx.set_sublayer(under, layer);
    let top = ctx.memory(|m| m.top_modal_layer() == Some(layer));
    // The menu itself may have closed on the same key by now.
    let menu = egui::Id::unique("dialog-menu");
    let was_open = ctx.data(|d| d.get_temp::<bool>(menu)).unwrap_or(false);
    let open = egui::Popup::is_any_open(ctx);
    ctx.data_mut(|d| d.insert_temp(menu, open));
    top && !was_open && ui.input(|i| i.key_pressed(egui::Key::Escape))
}

/// The same two buttons, added to a right-to-left row that holds more.
pub fn dialog_buttons_here(
    ui: &mut egui::Ui,
    confirm: &str,
    can_confirm: bool,
    destructive: bool,
) -> Option<bool> {
    let mut decision = held_until_answered(ui).then_some(false);
    {
        let mut confirm_button = |ui: &mut egui::Ui| {
            let button = primary_button(ui, confirm, destructive);
            if ui.add_enabled(can_confirm, button).clicked() {
                decision = Some(true);
            }
        };
        let cancel = egui::Button::new(t!("shared-cancel")).min_size(egui::vec2(84., style::CONTROL));
        if cfg!(target_os = "macos") {
            confirm_button(ui);
            if ui.add(cancel).clicked() {
                decision = Some(false);
            }
        } else {
            let cancelled = ui.add(cancel).clicked();
            confirm_button(ui);
            if cancelled {
                decision = Some(false);
            }
        }
    }
    decision
}

/// A square button that shows only an icon; `hint` names it on hover and
/// for assistive technology.
pub fn icon_button(ui: &mut egui::Ui, icon: Icon, selected: bool, hint: &str) -> egui::Response {
    let size = egui::vec2(28., style::CONTROL);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, hint)
    });
    if ui.is_rect_visible(rect) {
        let visuals = ui.visuals();
        let (fill, color) = if selected {
            (visuals.selection.bg_fill, visuals.selection.stroke.color)
        } else if !ui.is_enabled() {
            (Color32::TRANSPARENT, visuals.weak_text_color())
        } else if response.is_pointer_button_down_on() {
            (visuals.widgets.active.bg_fill, visuals.strong_text_color())
        } else if response.hovered() {
            (visuals.widgets.hovered.bg_fill, visuals.strong_text_color())
        } else {
            (Color32::TRANSPARENT, visuals.text_color())
        };
        ui.painter().rect_filled(rect, style::RADIUS, fill);
        icons::paint(ui.painter(), icon, rect.center(), 16., color);
    }
    response.on_hover_text(hint)
}

/// The same with a button's edge and fill, for an icon that stands by
/// itself, as beside a field.
pub fn icon_edge_button(ui: &mut egui::Ui, icon: Icon, hint: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(28., style::CONTROL), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), hint));
    if ui.is_rect_visible(rect) {
        let visuals = ui.visuals();
        let state = ui.style().interact(&response);
        let (fill, edge, color) = if ui.is_enabled() {
            (state.weak_bg_fill, state.bg_stroke, state.text_color())
        } else {
            (visuals.widgets.inactive.weak_bg_fill, visuals.widgets.noninteractive.bg_stroke, visuals.weak_text_color())
        };
        ui.painter().rect(rect, style::RADIUS, fill, edge, egui::StrokeKind::Inside);
        icons::paint(ui.painter(), icon, rect.center(), 16., color);
    }
    response.on_hover_text(hint)
}

/// A button with an icon before its text. Without `frame` it is drawn
/// flat until the pointer is over it (toolbars, favourites).
pub fn icon_text_button(
    ui: &mut egui::Ui,
    icon: Icon,
    text: &str,
    frame: bool,
    selected: bool,
) -> egui::Response {
    let padding = ui.spacing().button_padding;
    let galley = egui::WidgetText::from(text).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Button,
    );
    let icon_size = 14.;
    let gap = 6.;
    let size = egui::vec2(
        icon_size + gap + galley.size().x + 2. * padding.x.min(8.),
        style::CONTROL,
    );
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, text)
    });
    if ui.is_rect_visible(rect) {
        let visuals = ui.visuals();
        let state = ui.style().interact(&response);
        let (fill, stroke, color) = if selected {
            (
                visuals.selection.bg_fill,
                egui::Stroke::NONE,
                visuals.selection.stroke.color,
            )
        } else if !ui.is_enabled() {
            (
                if frame {
                    visuals.widgets.inactive.weak_bg_fill
                } else {
                    Color32::TRANSPARENT
                },
                if frame {
                    visuals.widgets.noninteractive.bg_stroke
                } else {
                    egui::Stroke::NONE
                },
                visuals.weak_text_color(),
            )
        } else if frame {
            (state.weak_bg_fill, state.bg_stroke, state.text_color())
        } else if response.hovered() || response.is_pointer_button_down_on() {
            (state.bg_fill, egui::Stroke::NONE, state.text_color())
        } else {
            (Color32::TRANSPARENT, egui::Stroke::NONE, state.text_color())
        };
        ui.painter()
            .rect(rect, style::RADIUS, fill, stroke, egui::StrokeKind::Inside);
        let left = rect.left() + padding.x.min(8.);
        icons::paint(
            ui.painter(),
            icon,
            egui::pos2(left + icon_size / 2., rect.center().y),
            icon_size,
            color,
        );
        ui.painter().galley(
            egui::pos2(
                left + icon_size + gap,
                rect.center().y - galley.size().y / 2.,
            ),
            galley,
            color,
        );
    }
    response
}

/// The text of a shortcut as menus and hints show it: "Ctrl+=" rather than
/// "Ctrl+Equals".
pub fn shortcut_text(ctx: &egui::Context, shortcut: &egui::KeyboardShortcut) -> String {
    tidy_shortcut(ctx.format_shortcut(shortcut))
}
/// Name the punctuation keys by their characters.
pub fn tidy_shortcut(text: String) -> String {
    let mut text = text;
    for (name, symbol) in [
        ("Equals", "="),
        ("Minus", "−"),
        ("Comma", ","),
        ("Plus", "+"),
    ] {
        if let Some(rest) = text.strip_suffix(name) {
            text = format!("{rest}{symbol}");
        }
    }
    text
}

/// A dialog inside a window: centred, fixed, with a title bar to close it.
pub fn dialog<'a>(title: &'a str, open: &'a mut bool) -> egui::Window<'a> {
    egui::Window::new(window_title(title))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0., 0.])
        .open(open)
}

/// A one-line text field as tall as a button.
pub fn text_edit(text: &mut String) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(text)
        .margin(egui::Margin::symmetric(6, 3))
        .min_size(egui::vec2(0., style::CONTROL))
        .align(egui::Align2::LEFT_CENTER)
}

/// A row of a menu opened by `menu_button`.
pub fn menu_item(ui: &mut egui::Ui, text: impl Into<String>, enabled: bool) -> egui::Response {
    ui.add_enabled(enabled, egui::Button::new(text.into()).frame(false))
}
/// A small heading inside a menu or a list.
pub fn caption(ui: &mut egui::Ui, text: &str) {
    quiet(ui, RichText::new(text).small());
}
/// A bold subheading inside a group ("Video outputs"). egui's own face has
/// no bold weight, so the text is drawn twice, the second a hair to the
/// right.
pub fn subheading(ui: &mut egui::Ui, text: &str) {
    let galley = egui::WidgetText::from(text).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Body,
    );
    let (rect, response) =
        ui.allocate_exact_size(galley.size() + egui::vec2(1., 0.), egui::Sense::hover());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Label, ui.is_enabled(), galley.text())
    });
    if ui.is_rect_visible(rect) {
        // Body text's own colour, and a fainter second pass: two full passes
        // double the edges' coverage and read brighter than the text around.
        let color = ui.visuals().text_color();
        let painter = ui.painter();
        painter.galley(rect.min, galley.clone(), color);
        painter.galley(
            rect.min + egui::vec2(0.5, 0.),
            galley,
            color.gamma_multiply(0.45),
        );
    }
}
/// A lamp: lit green when `on`, an empty ring when not.
pub fn dot(ui: &mut egui::Ui, on: bool) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(8., 16.), egui::Sense::hover());
    let color = on.then(|| style::ok(ui.visuals()));
    lamp(
        ui.painter(),
        rect.center(),
        color,
        style::secondary(ui.visuals()),
    );
}
/// A round lamp at `center`: filled with `lit`, or a ring in `unlit`
/// when it is off, so that on and off differ by more than colour.
pub fn lamp(painter: &egui::Painter, center: egui::Pos2, lit: Option<Color32>, unlit: Color32) {
    match lit {
        Some(color) => painter.circle_filled(center, 4., color),
        None => painter.circle_stroke(center, 3.5, egui::Stroke::new(1.0_f32, unlit)),
    };
}

/// The title of a window inside a window: the heading face at a size
/// that suits a title bar.
pub fn window_title(title: &str) -> RichText {
    RichText::new(title).heading().size(15.)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One frame of a page with a button and, over it, a dialog whose menu
    /// is open or not; the button's click and the dialog's answer.
    fn frame(ctx: &egui::Context, menu: bool, events: Vec<egui::Event>) -> (bool, Option<bool>) {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800., 600.))), events, ..Default::default() };
        let (mut behind, mut said) = (false, None);
        let mut out = ctx.run_ui(input, |ui| {
            behind = ui.button("Behind").clicked();
            let mut open = true;
            dialog("Dialog", &mut open).show(ui.ctx(), |ui| {
                let field = ui.label("Choice");
                egui::Popup::from_response(&field).open_memory(Some(egui::SetOpenCommand::Bool(menu))).show(|ui| ui.label("Item"));
                said = dialog_buttons(ui, "Add", true, false);
            });
        });
        out.textures_delta.clear();
        (behind, said)
    }

    fn escape() -> Vec<egui::Event> {
        vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]
    }

    #[test]
    fn escape_cancels_a_dialog_but_first_closes_the_menu_open_in_it() {
        let ctx = egui::Context::default();
        for _ in 0..3 {
            assert_eq!(frame(&ctx, true, Vec::new()).1, None);
        }
        assert_eq!(frame(&ctx, false, escape()).1, None, "the menu took it");
        assert_eq!(frame(&ctx, false, Vec::new()).1, None);
        assert_eq!(frame(&ctx, false, escape()).1, Some(false));
    }

    #[test]
    fn a_dialog_holds_what_is_behind_it() {
        let ctx = egui::Context::default();
        for _ in 0..3 {
            frame(&ctx, false, Vec::new());
        }
        let at = egui::pos2(20., 12.);
        let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        let clicked = [vec![egui::Event::PointerMoved(at)], vec![press(true)], vec![press(false)]].into_iter().any(|e| frame(&ctx, false, e).0);
        assert!(!clicked);
    }
}
