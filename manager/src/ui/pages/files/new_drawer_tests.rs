use super::browse::tests::common;
use super::*;
use crate::client::{Client, Endpoint};
use crate::fleet::Connection;
use crate::ui::kit::{Confirm, Kept, Pending};

const VOLUME: &str = "Drongo:Drongo:Xerox";

/// The Volumes tab on a real server, drawn frame after frame.
struct Live {
    _server: std::sync::Arc<drongo::server::Server>,
    conn: Connection,
    ctx: egui::Context,
    st: State,
    pending: Vec<Pending>,
}

impl Live {
    fn new(tag: &str) -> Live {
        let (server, address, session) = common::server(tag, drongo::api::caller::Scope::Admin);
        let conn = Connection::open("A".into(), Endpoint::with_session(address, session), Duration::from_secs(60), std::sync::Arc::new(|| {}));
        let mut live = Live { _server: server, conn, ctx: egui::Context::default(), st: State::default(), pending: Vec::new() };
        live.run("the drawers", |l| l.st.drawers.ok().is_some());
        live
    }

    /// Draw a frame with `events`, after `act`, returning painted text labels
    /// with their screen rectangles and whether a confirmation was asked for.
    fn step(&mut self, events: Vec<egui::Event>, act: impl FnOnce(&mut Here, &mut State)) -> (Vec<(String, egui::Rect)>, bool) {
        let Some(snap) = self.conn.snapshot() else { return (Vec::new(), false) };
        self.pending.retain(|p| self.conn.answer(p.id).is_none());
        let mut kept = Kept { searches: Vec::new(), save_as: Default::default() };
        let (mut confirm, mut actions, mut finder): (Option<Confirm>, _, _) = (None, Default::default(), Default::default());
        let mut here = Here::new(&mut self.conn, snap, &mut self.pending, &mut confirm, &mut actions, &mut kept, &mut finder, Vec::new());
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200., 800.))), events, ..Default::default() };
        let st = &mut self.st;
        act(&mut here, st);
        let mut out = self.ctx.run_ui(input, |ui| show(ui, &mut here, st));
        out.textures_delta.clear();
        let mut shown = Vec::new();
        for s in &out.shapes {
            collect_texts(&s.shape, &mut shown);
        }
        (shown, confirm.is_some())
    }

    /// Draw a frame, after `act`.
    fn frame(&mut self, act: impl FnOnce(&mut Here, &mut State)) {
        self.step(Vec::new(), act);
    }

    /// Click at `pos` with `button`, sending press then release on successive frames.
    fn click(&mut self, pos: egui::Pos2, button: egui::PointerButton) -> (Vec<(String, egui::Rect)>, bool) {
        self.step(vec![egui::Event::PointerMoved(pos)], |_, _| {});
        self.step(vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton { pos, button, pressed: true, modifiers: egui::Modifiers::NONE }], |_, _| {});
        self.step(vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton { pos, button, pressed: false, modifiers: egui::Modifiers::NONE }], |_, _| {})
    }

    fn run(&mut self, what: &str, mut until: impl FnMut(&Live) -> bool) {
        let start = std::time::Instant::now();
        loop {
            self.frame(|_, _| {});
            if until(self) {
                return;
            }
            assert!(start.elapsed() < Duration::from_secs(60), "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// What the Add button of the New Drawer dialog does.
    fn add(&mut self, name: &str) {
        self.frame(|here, st| {
            here.change("Added", "fs.drawer.add", json!({"volume": VOLUME, "name": name, "owner": "Alice Ames", "pageLimit": 0}));
            (st.drawer, st.detail_of, st.reread) = (Some(name.to_string()), None, true);
        });
    }
}

fn collect_texts(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
    if let egui::Shape::Text(t) = shape {
        let s = t.galley.text();
        if !s.is_empty() {
            out.push((s.to_string(), t.visual_bounding_rect()));
        }
    } else if let egui::Shape::Vec(v) = shape {
        v.iter().for_each(|s| collect_texts(s, out));
    }
}

fn find_text(shown: &[(String, egui::Rect)], label: &str) -> egui::Rect {
    shown.iter().find(|(s, _)| s == label).unwrap_or_else(|| panic!("expected text {label:?} in {shown:?}")).1
}

#[test]
fn a_new_drawer_is_shown_once_it_is_made_and_one_that_was_refused_is_not_looked_for() {
    let mut live = Live::new("new-drawer");
    live.add("*STAR Samples");
    live.run("the new drawer", |l| l.st.detail.ok().is_some_and(|d| !d.access.is_empty()) && !l.st.reread && l.st.drawers.at.is_some());
    live.run("the list to have it", |l| l.st.drawers.ok().is_some_and(|all| all.iter().any(|d| d.name == "*STAR Samples")));
    assert_eq!(live.st.drawer.as_deref(), Some("*STAR Samples"));
    live.add("#STAR Samples");
    live.run("the refusal", |l| l.st.drawer.is_none());
    let mut client = Client::new(live.conn.endpoint.clone());
    client.call("fs.drawer.delete", json!({"volume": VOLUME, "name": "*STAR Samples"})).unwrap();
}

#[test]
fn drawer_right_click_menu_in_place_rename_and_bottom_buttons() {
    let mut live = Live::new("drawer-menu");
    live.add("Alpha");
    live.run("Alpha", |l| l.st.drawers.ok().is_some_and(|all| all.iter().any(|d| d.name == "Alpha")) && !l.st.reread);
    live.add("Beta");
    live.run("Beta", |l| l.st.drawers.ok().is_some_and(|all| all.iter().any(|d| d.name == "Beta")) && !l.st.reread);

    // Draw a frame with Beta selected so the bottom drawer pane is shown, and
    // verify its buttons right to left: Properties…, Open in File Manager,
    // Remove Access Entry, Add Access Entry….
    let (shown, _) = live.step(Vec::new(), |_, _| {});
    // Bottom pane sits below y = 500 on our 1200x800 screen.
    let bottom: Vec<(String, egui::Rect)> = shown.iter().filter(|(_, r)| r.center().y > 500.).cloned().collect();
    let props_x = find_text(&bottom, "Properties…").center().x;
    let open_x = find_text(&bottom, "Open in File Manager").center().x;
    let remove_x = find_text(&bottom, "Remove Access Entry").center().x;
    let add_x = find_text(&bottom, "Add Access Entry…").center().x;
    assert!(props_x > open_x && open_x > remove_x && remove_x > add_x, "expected right-to-left order Properties > Open > Remove > Add, got ({props_x}, {open_x}, {remove_x}, {add_x})");

    // Right-click Alpha in the drawers grid: selects Alpha and shows the menu.
    let alpha_pos = shown.iter().find(|(s, r)| s == "Alpha" && r.center().y < 500.).unwrap().1.center();
    live.click(alpha_pos, egui::PointerButton::Secondary);
    let (shown, _) = live.step(Vec::new(), |_, _| {});
    assert_eq!(live.st.drawer.as_deref(), Some("Alpha"));
    assert_eq!(live.st.menu.as_deref(), Some("Alpha"));
    // Menu items top to bottom: Open in File Manager, Rename, Delete, Properties…
    let menu_open = shown.iter().filter(|(s, _)| s == "Open in File Manager").map(|(_, r)| *r).min_by(|a, b| a.top().total_cmp(&b.top())).unwrap();
    let menu_rename = find_text(&shown, "Rename");
    let menu_delete = find_text(&shown, "Delete");
    let menu_props = shown
        .iter()
        .filter(|(s, r)| s == "Properties…" && (r.left() - menu_rename.left()).abs() < 40.)
        .map(|(_, r)| *r)
        .next()
        .expect("Properties… in menu");
    assert!(menu_open.top() < menu_rename.top() && menu_rename.top() < menu_delete.top() && menu_delete.top() < menu_props.top());

    // Right-clicking Beta while Alpha's menu is open moves the menu to Beta and keeps it open.
    let beta_pos = shown.iter().find(|(s, r)| s == "Beta" && r.center().y < 500.).unwrap().1.center();
    live.click(beta_pos, egui::PointerButton::Secondary);
    let (shown, _) = live.step(Vec::new(), |_, _| {});
    assert_eq!(live.st.drawer.as_deref(), Some("Beta"));
    assert_eq!(live.st.menu.as_deref(), Some("Beta"));
    let menu_rename = find_text(&shown, "Rename");

    // Click Rename: starts in-place rename, focused with text selected.
    live.click(menu_rename.center(), egui::PointerButton::Primary);
    // One frame renders the TextEdit and requests focus + select-all; next frame has focus.
    live.step(Vec::new(), |_, _| {});
    assert!(live.st.renaming.is_some());

    // Typing replaces the selected name; Escape cancels and leaves Beta unchanged.
    live.step(vec![egui::Event::Text("Temporary".into())], |_, _| {});
    live.step(vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }], |_, _| {});
    assert!(live.st.renaming.is_none());
    assert_eq!(live.st.drawer.as_deref(), Some("Beta"));

    // Rename Beta to Gamma and press Enter to commit on the server.
    live.click(beta_pos, egui::PointerButton::Secondary);
    let (shown, _) = live.step(Vec::new(), |_, _| {});
    live.click(find_text(&shown, "Rename").center(), egui::PointerButton::Primary);
    live.step(Vec::new(), |_, _| {});
    live.step(vec![egui::Event::Text("Gamma".into())], |_, _| {});
    live.step(vec![egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }], |_, _| {});
    assert!(live.st.renaming.is_none());
    live.run("Gamma", |l| l.st.drawers.ok().is_some_and(|all| all.iter().any(|d| d.name == "Gamma") && !all.iter().any(|d| d.name == "Beta")) && !l.st.reread);
    assert_eq!(live.st.drawer.as_deref(), Some("Gamma"));

    // Properties… from the menu opens the drawer Properties dialog.
    let (shown, _) = live.step(Vec::new(), |_, _| {});
    let gamma_pos = shown.iter().find(|(s, r)| s == "Gamma" && r.center().y < 500.).unwrap().1.center();
    live.click(gamma_pos, egui::PointerButton::Secondary);
    let (shown, _) = live.step(Vec::new(), |_, _| {});
    let menu_rename = find_text(&shown, "Rename");
    let menu_props = shown
        .iter()
        .filter(|(s, r)| s == "Properties…" && (r.left() - menu_rename.left()).abs() < 40.)
        .map(|(_, r)| *r)
        .next()
        .expect("Properties… in menu");
    live.click(menu_props.center(), egui::PointerButton::Primary);
    assert!(matches!(live.st.dialog, Dialog::Drawer(ref e) if e.was.0 == "Gamma"));
    live.st.dialog = Dialog::None;

    // Delete from the menu asks for confirmation.
    live.click(gamma_pos, egui::PointerButton::Secondary);
    let (shown, _) = live.step(Vec::new(), |_, _| {});
    let (_, asked) = live.click(find_text(&shown, "Delete").center(), egui::PointerButton::Primary);
    assert!(asked, "Delete should ask for confirmation");

    // Open in File Manager from the menu switches to the Browse tab.
    live.click(gamma_pos, egui::PointerButton::Secondary);
    let (shown, _) = live.step(Vec::new(), |_, _| {});
    let menu_rename = find_text(&shown, "Rename");
    let menu_open = shown
        .iter()
        .filter(|(s, r)| s == "Open in File Manager" && (r.left() - menu_rename.left()).abs() < 40.)
        .map(|(_, r)| *r)
        .next()
        .expect("Open in File Manager in menu");
    live.click(menu_open.center(), egui::PointerButton::Primary);
    assert_eq!(live.st.tab, Tab::Browse);

    let mut client = Client::new(live.conn.endpoint.clone());
    client.call("fs.drawer.delete", json!({"volume": VOLUME, "name": "Alpha"})).unwrap();
    client.call("fs.drawer.delete", json!({"volume": VOLUME, "name": "Gamma"})).unwrap();
}
