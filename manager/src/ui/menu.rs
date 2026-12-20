//! Menus and their shortcuts, as Dunnock has them. One table, `menus`,
//! built from what the menus need to know (`MenuState`), drives both the
//! macOS application menu (through `muda`) and the in-window menu bar other
//! platforms draw; each action's shortcut is written once
//! (`MenuAction::accelerator`) and serves the native menu, the in-window
//! labels and the in-window key handling alike. The Edit menu (Cut, Copy,
//! Paste, Select All) acts on the text field with focus, in both.

use super::pages::Page;
use super::widgets;
use crate::saved::Appearance;
use eframe::egui;

/// On macOS the manager's own window keeps its menu in the system menu bar.
pub const NATIVE_MENU: bool = cfg!(target_os = "macos");

/// Where the menus are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bar {
    /// The system menu bar (the manager's own window on macOS).
    Native,
    /// The manager's own window's menu bar.
    InWindow,
    /// A menu bar inside another program's window: that program owns the
    /// look, the system menu bar and quitting.
    Embedded,
}

impl Bar {
    /// The bar for the manager's own window on this system.
    pub const fn own() -> Bar {
        if NATIVE_MENU { Bar::Native } else { Bar::InWindow }
    }
}

/// A menu command (from the window's menu bar or the macOS menu bar).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    AddServer,
    EditServer,
    RemoveServer,
    Preferences,
    Quit,
    Dashboard,
    Alarms,
    Activity,
    GoTo,
    Refresh,
    Appearance(Appearance),
    /// A page of the server shown.
    Page(Page),
    ApiConsole,
    CopyAlarms,
    About,
}

impl MenuAction {
    /// The action's shortcut in `muda` accelerator syntax (`CmdOrCtrl` is
    /// ⌘ on macOS and Ctrl elsewhere). The native menu parses it as is; the
    /// in-window menu shows and handles it as `shortcut`.
    pub fn accelerator(self) -> Option<&'static str> {
        let mac = cfg!(target_os = "macos");
        Some(match self {
            MenuAction::AddServer => "CmdOrCtrl+Shift+N",
            MenuAction::GoTo => "CmdOrCtrl+K",
            MenuAction::Refresh => "F5",
            MenuAction::Dashboard => "CmdOrCtrl+1",
            MenuAction::Alarms => "CmdOrCtrl+2",
            MenuAction::Activity => "CmdOrCtrl+3",
            MenuAction::Preferences if mac => "CmdOrCtrl+,",
            MenuAction::Quit if mac => "CmdOrCtrl+Q",
            MenuAction::EditServer
            | MenuAction::RemoveServer
            | MenuAction::Preferences
            | MenuAction::Quit
            | MenuAction::Appearance(_)
            | MenuAction::Page(_)
            | MenuAction::ApiConsole
            | MenuAction::CopyAlarms
            | MenuAction::About => return None,
        })
    }

    /// The same shortcut for egui's key handling and menu labels.
    pub fn shortcut(self) -> Option<egui::KeyboardShortcut> {
        parse_accelerator(self.accelerator()?)
    }

    /// Commands macOS keeps in the application menu instead of the bar.
    fn in_app_menu(self) -> bool {
        matches!(self, MenuAction::About | MenuAction::Preferences | MenuAction::Quit)
    }
}

fn parse_accelerator(accelerator: &str) -> Option<egui::KeyboardShortcut> {
    let mut modifiers = egui::Modifiers::NONE;
    let mut key = accelerator;
    while let Some((name, rest)) = key.split_once('+').filter(|(name, _)| !name.is_empty()) {
        modifiers |= match name {
            "CmdOrCtrl" => egui::Modifiers::COMMAND,
            "Cmd" => egui::Modifiers::MAC_CMD,
            "Ctrl" => egui::Modifiers::CTRL,
            "Shift" => egui::Modifiers::SHIFT,
            "Alt" => egui::Modifiers::ALT,
            _ => return None,
        };
        key = rest;
    }
    Some(egui::KeyboardShortcut::new(modifiers, egui::Key::from_name(key)?))
}

/// What the menus show: the commands that apply, and ticks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuState {
    /// A server's page is shown, so the server commands apply to it.
    pub server: bool,
    pub appearance: Appearance,
    pub bar: Bar,
    /// The language shown, so a change renames the native menu's items.
    pub locale: String,
}

/// How an item shows its state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    None,
    /// One of a set (a radio button in the window, a tick in the native menu).
    Radio(bool),
}

/// One row of a menu, rendered by both the native and the in-window menus.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Node {
    Item { action: MenuAction, text: String, enabled: bool, mark: Mark },
    Separator,
}

fn item(action: MenuAction, text: impl Into<String>, enabled: bool) -> Node {
    Node::Item { action, text: text.into(), enabled, mark: Mark::None }
}
fn radio(action: MenuAction, text: impl Into<String>, on: bool) -> Node {
    Node::Item { action, text: text.into(), enabled: true, mark: Mark::Radio(on) }
}

/// The menu bar, left to right. macOS adds its application, Edit and
/// Window menus and takes the commands `in_app_menu` names into the first.
fn menus(st: &MenuState) -> Vec<(String, Vec<Node>)> {
    let file = vec![
        item(MenuAction::AddServer, t!("menu-add-server"), true),
        item(MenuAction::EditServer, t!("menu-edit-server"), st.server),
        item(MenuAction::RemoveServer, t!("menu-remove-server"), st.server),
        Node::Separator,
        item(MenuAction::Preferences, if st.bar == Bar::Native { t!("menu-settings") } else { t!("menu-preferences") }, true),
        Node::Separator,
        item(
            MenuAction::Quit,
            match st.bar {
                Bar::Native => t!("menu-quit-app"),
                Bar::InWindow => t!("menu-quit"),
                Bar::Embedded => t!("menu-close-app"),
            },
            true,
        ),
    ];
    let mut view = vec![
        item(MenuAction::Dashboard, t!("menu-dashboard"), true),
        item(MenuAction::Alarms, t!("menu-alarms"), true),
        item(MenuAction::Activity, t!("menu-activity"), true),
        Node::Separator,
        item(MenuAction::GoTo, t!("menu-go-to"), true),
        item(MenuAction::Refresh, t!("menu-refresh"), true),
        Node::Separator,
    ];
    if st.bar != Bar::Embedded {
        view.extend([(Appearance::System, t!("menu-follow-system")), (Appearance::Light, t!("menu-light")), (Appearance::Dark, t!("menu-dark"))].map(|(a, t)| radio(MenuAction::Appearance(a), t, st.appearance == a)));
    } else {
        view.pop();
    }
    let server = Page::ALL.iter().map(|&p| item(MenuAction::Page(p), p.label(), st.server)).collect();
    let tools = vec![item(MenuAction::ApiConsole, t!("menu-api-console"), true), item(MenuAction::CopyAlarms, t!("menu-copy-alarms"), true)];
    let help = vec![item(MenuAction::About, t!("menu-about"), true)];
    vec![(t!("menu-file"), file), (t!("menu-view"), view), (t!("menu-server"), server), (t!("menu-tools"), tools), (t!("menu-help"), help)]
}

/// Every item that can be chosen now.
fn enabled_items(nodes: &[Node], out: &mut Vec<MenuAction>) {
    for node in nodes {
        if let Node::Item { action, enabled: true, .. } = node {
            out.push(*action);
        }
    }
}

/// The in-window menus' shortcut pressed in this frame, if any. Only where
/// the menu is in the window: the native menu handles its own keys.
pub fn shortcut(ctx: &egui::Context, st: &MenuState) -> Option<MenuAction> {
    if st.bar == Bar::Native {
        return None;
    }
    let mut actions = Vec::new();
    for (_, nodes) in menus(st) {
        enabled_items(&nodes, &mut actions);
    }
    let mut keys: Vec<_> = actions.iter().filter_map(|&a| Some((a, a.shortcut()?))).collect();
    // egui matches a shortcut without Shift to a key pressed with Shift
    // too, so the shifted ones are tried first.
    keys.sort_by_key(|(_, s)| !s.modifiers.shift);
    ctx.input_mut(|i| keys.iter().find(|(_, s)| i.consume_shortcut(s)).map(|(a, _)| *a))
}

/// The in-window menu bar, with the Edit menu after File (on macOS the
/// system menu bar has the same menus instead).
pub fn menu_bar(ui: &mut egui::Ui, st: &MenuState) -> Option<MenuAction> {
    let mut chosen = None;
    egui::MenuBar::new().ui(ui, |ui| {
        for (index, (title, nodes)) in menus(st).into_iter().enumerate() {
            ui.menu_button(title, |ui| {
                ui.spacing_mut().item_spacing.y = 2.;
                for node in nodes {
                    egui_node(ui, node, &mut chosen);
                }
            });
            // Edit, for the text fields, after File as on every platform.
            if index == 0 {
                edit_menu(ui);
            }
        }
    });
    chosen
}

fn egui_node(ui: &mut egui::Ui, node: Node, chosen: &mut Option<MenuAction>) {
    match node {
        Node::Item { action, text, enabled, mark } => {
            let clicked = match mark {
                Mark::None => {
                    let shortcut = action.shortcut().map(|s| widgets::shortcut_text(ui.ctx(), &s)).unwrap_or_default();
                    ui.add_enabled(enabled, egui::Button::new(text).frame(false).shortcut_text(shortcut)).clicked()
                }
                Mark::Radio(on) => ui.add_enabled(enabled, egui::RadioButton::new(on, text)).clicked(),
            };
            if clicked {
                *chosen = Some(action);
                ui.close();
            }
        }
        Node::Separator => {
            ui.separator();
        }
    }
}

/// A menu as the native menu bar shows it: without what the application
/// menu has, and with no separator first, last or after another.
#[cfg_attr(all(not(target_os = "macos"), not(test)), expect(dead_code, reason = "only the macOS menu bar uses this"))]
fn native_nodes(nodes: Vec<Node>) -> Vec<Node> {
    let mut out: Vec<Node> = Vec::new();
    for node in nodes {
        match node {
            Node::Item { action, .. } if action.in_app_menu() => {}
            Node::Separator if out.is_empty() || matches!(out.last(), Some(Node::Separator)) => {}
            node @ (Node::Item { .. } | Node::Separator) => out.push(node),
        }
    }
    if matches!(out.last(), Some(Node::Separator)) {
        out.pop();
    }
    out
}

#[cfg(target_os = "macos")]
pub use native::NativeMenu;

/// The Edit menu's commands, delivered to the text field that has focus.
/// The native menu and the in-window one share them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EditAction {
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
}

struct EditItem {
    action: EditAction,
    /// Native menu identifier.
    #[cfg_attr(not(target_os = "macos"), expect(dead_code, reason = "only the macOS menu bar uses this"))]
    id: &'static str,
    /// Its title's message id.
    title: &'static str,
    /// The command's key, with ⌘/Ctrl, and whether Shift is held too.
    key: egui::Key,
    shift: bool,
}

const fn edit_item(action: EditAction, id: &'static str, title: &'static str, key: egui::Key, shift: bool) -> EditItem {
    EditItem { action, id, title, key, shift }
}

const EDIT_ITEMS: [EditItem; 6] = [
    edit_item(EditAction::Undo, "edit-undo", t_id!("menu-undo"), egui::Key::Z, false),
    edit_item(EditAction::Redo, "edit-redo", t_id!("menu-redo"), egui::Key::Z, true),
    edit_item(EditAction::Cut, "edit-cut", t_id!("menu-cut"), egui::Key::X, false),
    edit_item(EditAction::Copy, "edit-copy", t_id!("menu-copy"), egui::Key::C, false),
    edit_item(EditAction::Paste, "edit-paste", t_id!("menu-paste"), egui::Key::V, false),
    edit_item(EditAction::SelectAll, "edit-select-all", t_id!("menu-select-all"), egui::Key::A, false),
];

/// A separator comes before these items.
const EDIT_SEPARATORS: [usize; 1] = [2];

impl EditItem {
    fn shortcut(&self) -> egui::KeyboardShortcut {
        let shift = if self.shift { egui::Modifiers::SHIFT } else { egui::Modifiers::NONE };
        egui::KeyboardShortcut::new(egui::Modifiers::COMMAND | shift, self.key)
    }

    /// The event that performs the command in the focused widget: the
    /// clipboard's own events, or the command's key as the platform sends
    /// it. Paste has none: `queue_edit` reads the clipboard for it.
    fn event(&self) -> Option<egui::Event> {
        let command = if cfg!(target_os = "macos") { egui::Modifiers::MAC_CMD } else { egui::Modifiers::CTRL };
        match self.action {
            EditAction::Cut => Some(egui::Event::Cut),
            EditAction::Copy => Some(egui::Event::Copy),
            EditAction::Paste => None,
            EditAction::Undo | EditAction::Redo | EditAction::SelectAll => Some(egui::Event::Key {
                key: self.key,
                physical_key: Some(self.key),
                pressed: true,
                repeat: false,
                modifiers: self.shortcut().modifiers | command,
            }),
        }
    }
}

/// The Edit commands waiting for the window's next frame.
fn pending_id() -> egui::Id {
    egui::Id::unique("drongo-manager-edit-events")
}
/// The widget the in-window Edit menu acts on, while it is open.
fn focus_id() -> egui::Id {
    egui::Id::unique("drongo-manager-edit-focus")
}
/// The selection of the text field the in-window Edit menu acts on.
fn selection_id() -> egui::Id {
    egui::Id::unique("drongo-manager-edit-selection")
}
/// The widget that gets the focus back with the command.
fn refocus_id() -> egui::Id {
    egui::Id::unique("drongo-manager-edit-refocus")
}

/// Queue an Edit command for the window's next frame. Paste reads the
/// clipboard here: on macOS ⌘V is the native menu's, and the window never
/// sees the key that would make eframe read it.
fn queue_edit(ctx: &egui::Context, item: &EditItem) {
    let event = item.event().or_else(|| clipboard_text().map(|text| egui::Event::Paste(text.replace("\r\n", "\n"))));
    match event {
        Some(event) => {
            ctx.data_mut(|d| d.get_temp_mut_or_default::<Vec<egui::Event>>(pending_id()).push(event));
            ctx.request_repaint();
        }
        // The clipboard could not be read here: let eframe try.
        None => ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste),
    }
}

/// The host clipboard's text, if it has any.
#[cfg(not(test))]
fn clipboard_text() -> Option<String> {
    arboard::Clipboard::new().ok()?.get_text().ok().filter(|t| !t.is_empty())
}

/// Tests paste from their own clipboard, not the host's.
#[cfg(test)]
fn clipboard_text() -> Option<String> {
    tests::CLIPBOARD.with(|c| c.borrow().clone())
}

/// A command from the in-window Edit menu. The click that chose it may have
/// pressed and released in one frame, and egui takes focus from a widget,
/// later in such a frame, for a press anywhere else. So the focus comes
/// back, with its selection, and the command's event arrives, at the start
/// of the next frame (`edit_events`).
fn dispatch_edit(ctx: &egui::Context, item: &EditItem) {
    let Some(widget) = ctx.data(|d| d.get_temp::<Option<egui::Id>>(focus_id()).flatten()) else { return };
    ctx.data_mut(|d| d.insert_temp(refocus_id(), Some(widget)));
    queue_edit(ctx, item);
}

/// Call at the start of every frame: gives the in-window Edit menu's
/// target its focus back, and hands the window the Edit commands chosen.
pub fn edit_events(ctx: &egui::Context) {
    if let Some(widget) = ctx.data_mut(|d| d.remove_temp::<Option<egui::Id>>(refocus_id()).flatten()) {
        ctx.memory_mut(|m| m.request_focus(widget));
        // egui narrows a text field's selection to its cursor once the field
        // has lost focus; the command acts on the selection it had.
        if let Some(range) = ctx.data_mut(|d| d.remove_temp::<egui::text::CCursorRange>(selection_id())) {
            if let Some(mut state) = egui::text_edit::TextEditState::load(ctx, widget) {
                state.cursor.set_char_range(Some(range));
                state.store(ctx, widget);
            }
        }
    }
    let events: Vec<egui::Event> = ctx.data_mut(|d| d.remove_temp(pending_id())).unwrap_or_default();
    if !events.is_empty() {
        ctx.input_mut(|i| i.events.extend(events));
    }
}

/// The in-window Edit menu. Its keys are the platform's own, handled by the
/// focused widget; only clicks need dispatching.
fn edit_menu(ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    let focus_before_open = ctx.memory(|m| m.focused());
    let response = ui.menu_button(t!("menu-edit"), |ui| {
        ui.spacing_mut().item_spacing.y = 2.;
        for (index, item) in EDIT_ITEMS.iter().enumerate() {
            if EDIT_SEPARATORS.contains(&index) {
                ui.separator();
            }
            let button = egui::Button::new(crate::i18n::text(item.title, None)).frame(false).shortcut_text(widgets::shortcut_text(&ctx, &item.shortcut()));
            if ui.add(button).clicked() {
                dispatch_edit(&ctx, item);
                ui.close();
            }
        }
    });
    // Remember the focused widget, and its selection, when the pointer goes
    // down on Edit: egui takes the focus away later in that same frame, and
    // the menu bar comes before the window's widgets, so it is still named
    // here. A press that finds nothing focused (Edit pressed again to close
    // the menu) keeps the earlier target.
    let pressed = response.response.contains_pointer() && ctx.input(|i| i.pointer.any_pressed());
    if focus_before_open.is_some() && pressed {
        let selection = focus_before_open.and_then(|w| egui::text_edit::TextEditState::load(&ctx, w)).and_then(|s| s.cursor.char_range());
        ctx.data_mut(|d| {
            d.insert_temp(focus_id(), focus_before_open);
            match selection {
                Some(range) => {
                    d.insert_temp(selection_id(), range);
                }
                None => d.remove::<egui::text::CCursorRange>(selection_id()),
            }
        });
    }
}

/// The macOS application menu, built from the same table, with the
/// application, Edit and Window menus a Mac application has.
#[cfg(target_os = "macos")]
mod native {
    use super::{menus, native_nodes, queue_edit, MenuAction, MenuState, Node, EDIT_ITEMS, EDIT_SEPARATORS};
    use eframe::egui;
    use muda::accelerator::Accelerator;
    use muda::{CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem as P, Submenu};
    use std::sync::mpsc::{channel, Receiver};

    /// A built row of a native menu, matching a `Node`.
    enum Entry {
        Item(MenuAction, MenuItem),
        Check(MenuAction, CheckMenuItem),
        Separator,
    }

    fn accelerator(action: MenuAction) -> Option<Accelerator> {
        action.accelerator().and_then(|a| a.parse().ok())
    }

    fn build(menu: &Submenu, nodes: &[Node]) -> Vec<Entry> {
        let mut entries = Vec::new();
        for node in nodes {
            let entry = match node {
                Node::Item { action, text, enabled, mark: super::Mark::None } => {
                    let item = MenuItem::new(text, *enabled, accelerator(*action));
                    let _ = menu.append(&item);
                    Entry::Item(*action, item)
                }
                Node::Item { action, text, enabled, mark: super::Mark::Radio(on) } => {
                    let item = CheckMenuItem::new(text, *enabled, *on, accelerator(*action));
                    let _ = menu.append(&item);
                    Entry::Check(*action, item)
                }
                Node::Separator => {
                    let _ = menu.append(&P::separator());
                    Entry::Separator
                }
            };
            entries.push(entry);
        }
        entries
    }

    fn update(nodes: &[Node], entries: &[Entry]) {
        for (node, entry) in nodes.iter().zip(entries) {
            match (node, entry) {
                (Node::Item { text, enabled, .. }, Entry::Item(_, item)) => {
                    item.set_text(text);
                    item.set_enabled(*enabled);
                }
                (Node::Item { text, enabled, mark, .. }, Entry::Check(_, item)) => {
                    item.set_text(text);
                    item.set_enabled(*enabled);
                    item.set_checked(*mark == super::Mark::Radio(true));
                }
                (Node::Separator, Entry::Item(..) | Entry::Check(..) | Entry::Separator) | (Node::Item { .. }, Entry::Separator) => {}
            }
        }
    }

    fn find(entries: &[Entry], id: &MenuId) -> Option<MenuAction> {
        entries.iter().find_map(|entry| match entry {
            Entry::Item(action, item) if item.id() == id => Some(*action),
            Entry::Check(action, item) if item.id() == id => Some(*action),
            Entry::Item(..) | Entry::Check(..) | Entry::Separator => None,
        })
    }

    fn find_node(nodes: &[Node], action: MenuAction) -> Option<&Node> {
        nodes.iter().find(|node| matches!(node, Node::Item { action: a, .. } if *a == action))
    }

    pub struct NativeMenu {
        _menu: Menu,
        receiver: Receiver<MenuId>,
        /// The application menu's commands (About, Settings, Quit).
        app: Vec<(MenuAction, MenuItem)>,
        /// The table's menus, in order, with their built rows.
        bar: Vec<(Submenu, Vec<Entry>)>,
        state: Option<MenuState>,
    }

    impl NativeMenu {
        /// Build the menu bar and install it as the application's.
        pub fn install(ctx: &egui::Context, st: &MenuState) -> Option<NativeMenu> {
            let menu = Menu::new();
            let table = menus(st);
            let all: Vec<Node> = table.iter().flat_map(|(_, nodes)| nodes.clone()).collect();
            let app_item = |action: MenuAction| {
                let (text, enabled) = match find_node(&all, action) {
                    Some(Node::Item { text, enabled, .. }) => (text.clone(), *enabled),
                    Some(Node::Separator) | None => (String::new(), true),
                };
                (action, MenuItem::new(text, enabled, accelerator(action)))
            };
            let app = vec![app_item(MenuAction::About), app_item(MenuAction::Preferences), app_item(MenuAction::Quit)];
            let [about, settings, quit] = [&app.first()?.1, &app.get(1)?.1, &app.get(2)?.1];
            let app_menu = Submenu::with_items(
                t!("app-title"),
                true,
                &[about, &P::separator(), settings, &P::separator(), &P::services(None), &P::separator(), &P::hide(None), &P::hide_others(None), &P::show_all(None), &P::separator(), quit],
            )
            .ok()?;
            menu.append(&app_menu).ok()?;

            // Edit, for the text fields: after File, as on every Mac.
            let edit = Submenu::new(t!("menu-edit"), true);
            for (n, item) in EDIT_ITEMS.iter().enumerate() {
                if EDIT_SEPARATORS.contains(&n) {
                    edit.append(&P::separator()).ok()?;
                }
                let accelerator = format!("CmdOrCtrl+{}{}", if item.shift { "Shift+" } else { "" }, item.key.name()).parse().ok();
                edit.append(&MenuItem::with_id(item.id, crate::i18n::text(item.title, None), true, accelerator)).ok()?;
            }
            let window = Submenu::with_items(t!("menu-window"), true, &[&P::minimize(None), &P::maximize(None), &P::separator(), &P::close_window(None)]).ok()?;

            let count = table.len();
            let mut bar = Vec::new();
            let mut help = None;
            for (index, (title, nodes)) in table.into_iter().enumerate() {
                if index + 1 == count {
                    menu.append(&window).ok()?;
                }
                let submenu = Submenu::new(title, true);
                let entries = build(&submenu, &native_nodes(nodes));
                menu.append(&submenu).ok()?;
                if index == 0 {
                    menu.append(&edit).ok()?;
                }
                if index + 1 == count {
                    help = Some(submenu.clone());
                }
                bar.push((submenu, entries));
            }

            menu.init_for_nsapp();
            window.set_as_windows_menu_for_nsapp();
            if let Some(help) = help {
                help.set_as_help_menu_for_nsapp();
            }

            let (sender, receiver) = channel();
            let repaint = ctx.clone();
            MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
                if let Some(item) = EDIT_ITEMS.iter().find(|e| e.id == event.id.0) {
                    queue_edit(&repaint, item);
                } else {
                    let _ = sender.send(event.id);
                }
                repaint.request_repaint();
            }));

            Some(NativeMenu { _menu: menu, receiver, app, bar, state: None })
        }

        /// Bring the menus up to date with the application.
        pub fn refresh(&mut self, s: &MenuState) {
            if self.state.as_ref() == Some(s) {
                return;
            }
            let table = menus(s);
            for ((_, nodes), (_, entries)) in table.iter().zip(&self.bar) {
                update(&native_nodes(nodes.clone()), entries);
            }
            let all: Vec<Node> = table.into_iter().flat_map(|(_, nodes)| nodes).collect();
            for (action, item) in &self.app {
                if let Some(Node::Item { text, enabled, .. }) = find_node(&all, *action) {
                    item.set_text(text);
                    item.set_enabled(*enabled);
                }
            }
            self.state = Some(s.clone());
        }

        /// Commands chosen since the last call.
        pub fn take_actions(&mut self) -> Vec<MenuAction> {
            let mut out = Vec::new();
            while let Ok(id) = self.receiver.try_recv() {
                let app = self.app.iter().find(|(_, item)| item.id() == &id).map(|(a, _)| *a);
                if let Some(a) = app.or_else(|| self.bar.iter().find_map(|(_, entries)| find(entries, &id))) {
                    out.push(a);
                }
                // Check items toggle themselves when chosen; the next
                // `refresh` puts them back to the application's state.
                self.state = None;
            }
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    thread_local! {
        /// What `clipboard_text` returns in tests.
        pub(super) static CLIPBOARD: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
    }

    fn state() -> MenuState {
        MenuState { server: false, appearance: Appearance::System, bar: Bar::own(), locale: crate::i18n::current() }
    }

    fn all_items(nodes: &[Node], out: &mut Vec<MenuAction>) {
        for node in nodes {
            if let Node::Item { action, .. } = node {
                out.push(*action);
            }
        }
    }

    #[test]
    fn inside_another_program_the_menus_offer_no_appearance_and_close_rather_than_quit() {
        let st = MenuState { bar: Bar::Embedded, ..state() };
        let mut actions = Vec::new();
        for (_, nodes) in menus(&st) {
            all_items(&nodes, &mut actions);
        }
        assert!(!actions.iter().any(|a| matches!(a, MenuAction::Appearance(_))));
        let file = menus(&st).into_iter().next().map(|(_, n)| n).unwrap_or_default();
        assert!(file.iter().any(|n| matches!(n, Node::Item { action: MenuAction::Quit, text, .. } if text == "Close Drongo Manager")));
        assert!(matches!(menus(&st).get(1).and_then(|(_, n)| n.last()), Some(Node::Item { .. })), "no separator left at the end of View");
    }

    #[test]
    fn every_accelerator_parses_for_egui() {
        let mut actions = Vec::new();
        for (_, nodes) in menus(&state()) {
            all_items(&nodes, &mut actions);
        }
        for a in actions {
            if let Some(acc) = a.accelerator() {
                assert!(a.shortcut().is_some(), "{a:?}: {acc}");
            }
        }
        let add = MenuAction::AddServer.shortcut().unwrap();
        assert!(add.modifiers.command && add.modifiers.shift && add.logical_key == egui::Key::N);
        assert_eq!(MenuAction::Refresh.shortcut().map(|s| s.logical_key), Some(egui::Key::F5));
    }

    /// Paste from the Edit menu reads the clipboard itself: on macOS ⌘V is
    /// the menu's, and eframe never sees the key.
    #[test]
    fn paste_from_the_edit_menu_brings_the_clipboards_text() {
        let ctx = egui::Context::default();
        let paste = EDIT_ITEMS.iter().find(|i| i.action == EditAction::Paste).unwrap();
        CLIPBOARD.with(|c| *c.borrow_mut() = Some("drongo-abc\r\n".into()));
        queue_edit(&ctx, paste);
        let queued: Vec<egui::Event> = ctx.data_mut(|d| d.remove_temp(pending_id())).unwrap_or_default();
        assert_eq!(queued, vec![egui::Event::Paste("drongo-abc\n".into())]);
    }

    #[test]
    fn edit_menu_commands_go_to_the_widget_focused_before_the_menu() {
        let ctx = egui::Context::default();
        let text = std::cell::RefCell::new(String::from("abc"));
        let field = std::cell::Cell::new(None);
        let edit_at = std::cell::Cell::new(egui::Pos2::ZERO);
        let frame = |events: Vec<egui::Event>, command: Option<EditAction>| {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 400.0))), events, ..Default::default() };
            let mut output = ctx.run_ui(input, |root| {
                edit_events(root.ctx());
                egui::Panel::top("menu").show(root, |ui| {
                    egui::MenuBar::new().ui(ui, |ui| {
                        edit_at.set(ui.cursor().min + egui::vec2(8.0, 8.0));
                        edit_menu(ui);
                    });
                });
                if let Some(action) = command {
                    let item = EDIT_ITEMS.iter().find(|i| i.action == action).unwrap();
                    dispatch_edit(root.ctx(), item);
                }
                egui::CentralPanel::default().show(root, |ui| {
                    let response = ui.text_edit_singleline(&mut *text.borrow_mut());
                    if field.get().is_none() {
                        response.request_focus();
                        field.set(Some(response.id));
                    }
                });
            });
            output.textures_delta.clear();
            ctx.memory(|m| m.focused())
        };
        frame(vec![], None);
        frame(vec![], None);
        let button = |pressed| egui::Event::PointerButton { pos: edit_at.get(), button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        let click = vec![egui::Event::PointerMoved(edit_at.get()), button(true), button(false)];
        CLIPBOARD.with(|c| *c.borrow_mut() = Some("xyz".into()));
        assert_eq!(frame(click.clone(), None), None, "the press took focus");
        frame(vec![button(true), button(false)], Some(EditAction::Paste));
        assert_eq!(frame(vec![], None), field.get());
        assert_eq!(*text.borrow(), "abcxyz");
        for action in [EditAction::SelectAll, EditAction::Cut] {
            frame(click.clone(), None);
            frame(vec![button(true), button(false)], Some(action));
            assert_eq!(frame(vec![], None), field.get());
        }
        assert_eq!(*text.borrow(), "");
    }

    #[test]
    fn native_menus_leave_the_application_menus_commands_out_and_tidy_separators() {
        for (title, nodes) in menus(&state()) {
            let nodes = native_nodes(nodes);
            assert!(!matches!(nodes.first(), Some(Node::Separator)), "{title}");
            assert!(!matches!(nodes.last(), Some(Node::Separator)), "{title}");
            assert!(nodes.windows(2).all(|w| !matches!(w, [Node::Separator, Node::Separator])), "{title}");
            let mut actions = Vec::new();
            all_items(&nodes, &mut actions);
            assert!(actions.iter().all(|a| !a.in_app_menu()), "{title}");
        }
    }

    #[test]
    fn in_window_shortcuts_come_from_the_menu_table() {
        let ctx = egui::Context::default();
        let press = |key, modifiers, st: &MenuState| {
            let input = egui::RawInput { events: vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }], ..Default::default() };
            let mut got = None;
            let mut output = ctx.run_ui(input, |ui| got = shortcut(ui.ctx(), st));
            output.textures_delta.clear();
            got
        };
        if NATIVE_MENU {
            assert_eq!(press(egui::Key::K, egui::Modifiers::COMMAND, &state()), None);
            return;
        }
        assert_eq!(press(egui::Key::K, egui::Modifiers::COMMAND, &state()), Some(MenuAction::GoTo));
        assert_eq!(press(egui::Key::N, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, &state()), Some(MenuAction::AddServer));
        assert_eq!(press(egui::Key::F5, egui::Modifiers::NONE, &state()), Some(MenuAction::Refresh));
    }
}
