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

    /// Draw a frame, after `act`.
    fn frame(&mut self, act: impl FnOnce(&mut Here, &mut State)) {
        let Some(snap) = self.conn.snapshot() else { return };
        self.pending.retain(|p| self.conn.answer(p.id).is_none());
        let mut kept = Kept { searches: Vec::new(), save_as: Default::default() };
        let (mut confirm, mut actions, mut finder): (Option<Confirm>, _, _) = (None, Default::default(), Default::default());
        let mut here = Here::new(&mut self.conn, snap, &mut self.pending, &mut confirm, &mut actions, &mut kept, &mut finder, Vec::new());
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200., 800.))), ..Default::default() };
        let st = &mut self.st;
        act(&mut here, st);
        self.ctx.run_ui(input, |ui| show(ui, &mut here, st)).textures_delta.clear();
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
