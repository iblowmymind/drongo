//! Backup and restore of the File Service: a volume or one file drawer to
//! an archive file on the server's computer, now or on a schedule, and
//! back.  The server does both in the background; this page follows it.

use super::super::grid::{Col, Grid};
use super::super::kit::{self, Fetch, Here};
use super::super::{frame, style, widgets};
use super::boot::chosen_or_prompt;
use crate::fleet::now_unix;
use crate::model::{BackupContents, BackupJob, BackupKind, BackupMade, Backups, DrawerLine, Mirror, MirrorStage, MirrorStarted, Volume};
use eframe::egui::{self, RichText};
use serde_json::{json, Value};
use std::time::Duration;

/// What is backed up: a volume, or a file drawer on it (empty: all).
#[derive(Clone, Debug, PartialEq, Eq)]
struct Target {
    volume: String,
    drawer: String,
}

impl Target {
    fn text(&self) -> String {
        let volume = self.volume.split(':').next().unwrap_or(&self.volume);
        if self.drawer.is_empty() { volume.to_string() } else { format!("{volume} / {}", self.drawer) }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Existing {
    #[default]
    Newer,
    Overwrite,
    Version,
}

impl Existing {
    fn api(self) -> &'static str {
        match self {
            Existing::Newer => "newer",
            Existing::Overwrite => "overwrite",
            Existing::Version => "version",
        }
    }
}

#[derive(Default)]
struct BackupForm {
    target: Option<Target>,
    path: String,
    full: Option<bool>,
}

#[derive(Default)]
struct RestoreForm {
    path: String,
    contents: Fetch<BackupContents>,
    /// The path `contents` is of.
    asked: Option<String>,
    volume: Option<String>,
    /// The drawer to restore; empty for everything.
    drawer: Option<String>,
    existing: Existing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unit {
    Hours,
    Days,
}

impl Unit {
    const ALL: [Unit; 2] = [Unit::Hours, Unit::Days];

    fn text(self) -> String {
        match self {
            Unit::Hours => t!("backup-unit-hours"),
            Unit::Days => t!("backup-unit-days"),
        }
    }

    fn hours(self) -> u32 {
        match self {
            Unit::Hours => 1,
            Unit::Days => 24,
        }
    }
}

/// Mirror from PARC Archive, while its dialog is open.
#[derive(Default)]
struct MirrorForm {
    paths: String,
    /// Whether it was on screen: the field has the keys from the start.
    shown: bool,
    started: Fetch<MirrorStarted>,
}

impl MirrorForm {
    /// The mirror it started, or found under way.
    fn mirror<'a>(&self, list: &'a Backups) -> Option<&'a Mirror> {
        let id = self.started.ok()?.id;
        list.mirror.as_ref().filter(|m| m.id == id)
    }
}

/// A schedule being made or changed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Schedule {
    /// The one being changed keeps its target.
    old: bool,
    target: Option<Target>,
    path: String,
    /// Where it goes when that is no archive, which only the Executive
    /// changes.
    elsewhere: Option<String>,
    every: String,
    unit: Option<Unit>,
    start: String,
    stop: String,
    cycle: String,
}

/// The longest between backups and the longest cycle, in days.
const MAX_DAYS: u32 = 90;

fn is_time(t: &str) -> bool {
    let part = |s: &str, end: u32| s.parse::<u32>().is_ok_and(|n| n < end);
    t.trim().split_once(':').is_some_and(|(h, m)| part(h, 24) && m.len() == 2 && part(m, 60))
}

fn is_archive(path: &str) -> bool {
    [".tar.gz", ".tgz"].iter().any(|e| path.trim().ends_with(e))
}

impl Schedule {
    fn of(j: &BackupJob) -> Schedule {
        let unit = if j.hours.is_multiple_of(24) { Unit::Days } else { Unit::Hours };
        Schedule {
            old: true,
            target: Some(target_of(&j.volume, &j.drawer)),
            path: j.path.clone().unwrap_or_default(),
            elsewhere: j.path.is_none().then(|| j.to.clone()),
            every: (j.hours / unit.hours()).to_string(),
            unit: Some(unit),
            start: j.start.clone(),
            stop: j.stop.clone(),
            cycle: j.cycle.to_string(),
        }
    }

    /// The parameters of `fs.backup.schedule.set`, once complete.
    fn params(&self) -> Option<Value> {
        let t = self.target.as_ref()?;
        let hours = self.every.trim().parse::<u32>().ok()?.checked_mul(self.unit?.hours()).filter(|h| (1..=MAX_DAYS * 24).contains(h))?;
        let cycle = self.cycle.trim().parse::<u32>().ok().filter(|d| *d <= MAX_DAYS)?;
        if ![&self.start, &self.stop].iter().all(|t| t.trim().is_empty() || is_time(t)) || (self.elsewhere.is_none() && !is_archive(&self.path)) {
            return None;
        }
        let mut p = json!({"volume": t.volume, "drawer": t.drawer, "hours": hours, "cycle": cycle, "start": self.start.trim(), "stop": self.stop.trim()});
        if let Some(p) = p.as_object_mut().filter(|_| self.elsewhere.is_none()) {
            p.insert("path".into(), json!(self.path.trim()));
        }
        Some(p)
    }
}

#[derive(Default)]
pub struct State {
    drawers: DrawersOf,
    list: Fetch<Backups>,
    /// Re-read `list` once pending changes settle.
    reread: bool,
    backup: BackupForm,
    restore: RestoreForm,
    /// The chosen schedule.
    job: Option<Target>,
    /// The chosen backup.
    made: Option<i64>,
    schedule: Option<Schedule>,
    mirror: Option<MirrorForm>,
}

fn target_of(volume: &str, drawer: &str) -> Target {
    Target { volume: volume.into(), drawer: drawer.into() }
}

/// How often a schedule runs, in words.
fn schedule_text(j: &BackupJob) -> String {
    let every = if j.hours.is_multiple_of(24) { t!("backup-every-days", count = j.hours / 24) } else { t!("backup-every-hours", count = j.hours) };
    match (j.start.as_str(), j.stop.as_str()) {
        ("", "") => every,
        (start, "") => t!("backup-from", every = every, start = start),
        ("", stop) => t!("backup-until", every = every, stop = stop),
        (start, stop) => t!("backup-between", every = every, start = start, stop = stop),
    }
}

/// A container the server takes for a drawer's name: `'` quotes what
/// would mean something else.
fn container(drawer: &str) -> String {
    drawer.replace('\'', "''").replace('/', "'/")
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State, volumes: &[Volume]) {
    if !here.may("fs.backup.list") {
        kit::unavailable(ui, here.allowed("fs.backup.list"));
        return;
    }
    if st.reread && here.settled() {
        st.reread = false;
        st.list.expire();
    }
    let running = st.mirror.is_some() || st.list.ok().is_some_and(|l| !l.running.is_empty() || mirroring(l).is_some());
    st.list.keep_fresh(here.conn, "fs.backup.list", Value::Null, Duration::from_secs(if running { 1 } else { 5 }));
    let Some(list) = st.list.ok().cloned() else {
        frame::padded(ui, |ui| {
            st.list.show(ui);
        });
        return;
    };
    ui.add_space(10.);
    frame::panels(ui, |ui| {
        progress(ui, here, st, &list);
        frame::row_of(ui, 2, |ui, n| match n {
            0 => frame::panel(ui, &t!("backup-title"), |_| {}, |ui| frame::padded(ui, |ui| backup_card(ui, here, st, volumes))),
            _ => frame::panel(ui, &t!("backup-restore-title"), |_| {}, |ui| frame::padded(ui, |ui| restore_card(ui, here, st, volumes, &list))),
        });
        schedules(ui, here, st, &list);
        made(ui, here, st, &list);
    });
    schedule_dialog(ui.ctx(), here, st, volumes);
    mirror_dialog(ui.ctx(), here, st, &list);
}

/// The mirror whose files are being downloaded.
fn mirroring(list: &Backups) -> Option<&Mirror> {
    list.mirror.as_ref().filter(|m| matches!(m.stage, MirrorStage::Finding | MirrorStage::Downloading))
}

/// What runs now, each with Stop.
fn progress(ui: &mut egui::Ui, here: &mut Here, st: &mut State, list: &Backups) {
    for r in &list.running {
        ui.horizontal(|ui| {
            ui.spinner();
            let name = target_of(&r.volume, &r.drawer).text();
            ui.label(widgets::strong(
                ui,
                match r.kind {
                    BackupKind::Backup => t!("backup-running", target = name),
                    BackupKind::Restore => t!("backup-restore-running", target = name),
                    BackupKind::Copy => t!("backup-copying", target = name),
                },
            ));
            widgets::quiet(ui, t!("backup-so-far", count = r.files, size = kit::bytes(r.bytes as f64)));
            if here.button(ui, "fs.backup.stop", &t!("backup-stop")) {
                here.change(t!("backup-stopped", volume = &r.volume), "fs.backup.stop", json!({"volume": r.volume}));
                st.reread = true;
            }
        });
    }
    // One that another Manager started, or this one before it was closed.
    if let Some(m) = mirroring(list).filter(|_| st.mirror.is_none()) {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(widgets::strong(ui, t!("backup-mirror-running")));
            if m.stage == MirrorStage::Downloading {
                widgets::quiet(ui, downloaded(m));
            }
            if here.button(ui, "fs.mirror.stop", &t!("backup-stop")) {
                cancel_mirror(here);
                st.reread = true;
            }
        });
    }
}

fn downloaded(m: &Mirror) -> String {
    t!("backup-mirror-downloaded", done = kit::bytes(m.bytes as f64), all = kit::bytes(m.all_bytes as f64))
}

fn cancel_mirror(here: &mut Here) {
    here.change(t!("backup-mirror-stopped"), "fs.mirror.stop", Value::Null);
}

/// The drawers of the volume last chosen in a target.
#[derive(Default)]
struct DrawersOf {
    volume: String,
    list: Fetch<Vec<DrawerLine>>,
}

/// A volume, and all of it or one of its drawers.
fn target_menu(ui: &mut egui::Ui, here: &mut Here, id: &str, volumes: &[Volume], drawers: &mut DrawersOf, target: &mut Option<Target>) {
    let volume = target.as_ref().map(|t| t.volume.clone()).unwrap_or_default();
    let short = |v: &str| v.split(':').next().unwrap_or(v).to_string();
    egui::ComboBox::from_id_salt((id, "volume")).width(160.).selected_text(chosen_or_prompt(&volume, short(&volume))).show_ui(ui, |ui| {
        for v in volumes {
            if ui.selectable_label(v.name == volume, short(&v.name)).clicked() {
                *target = Some(target_of(&v.name, ""));
            }
        }
    });
    let Some(t) = target else { return };
    if drawers.volume != t.volume {
        *drawers = DrawersOf { volume: t.volume.clone(), list: Fetch::default() };
    }
    drawers.list.keep_fresh(here.conn, "fs.drawers", json!({"volume": t.volume}), Duration::from_secs(30));
    let shown = if t.drawer.is_empty() { t!("backup-whole-volume") } else { t.drawer.clone() };
    egui::ComboBox::from_id_salt((id, "drawer")).width(180.).height(400.).selected_text(shown).show_ui(ui, |ui| {
        ui.selectable_value(&mut t.drawer, String::new(), t!("backup-whole-volume"));
        for d in drawers.list.ok().into_iter().flatten() {
            ui.selectable_value(&mut t.drawer, d.name.clone(), &d.name);
        }
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pick {
    Open,
    Save,
}

/// An archive's path on the server, with Browse when the server is this
/// computer.
fn path_field(ui: &mut egui::Ui, here: &Here, path: &mut String, pick: Pick) -> egui::Response {
    let local = here.conn.endpoint.is_here();
    let r = ui.add(widgets::text_edit(path).desired_width(260.));
    if local && ui.button(t!("backup-browse")).clicked() {
        let picked = crate::host::pick_path((&t!("backup-archives"), &["gz", "tgz"]), pick == Pick::Save);
        if let Some(p) = picked {
            *path = p.to_string_lossy().into_owned();
            if pick == Pick::Save && !is_archive(path) {
                let stem = path.strip_suffix(".gz").unwrap_or(path);
                *path = format!("{stem}.tar.gz");
            }
        }
    }
    r
}

/// The label of a path's row: where the path is.
fn path_label(here: &Here) -> String {
    if here.conn.endpoint.is_here() { t!("backup-row-archive") } else { t!("backup-row-archive-server") }
}

fn path_warning(ui: &mut egui::Ui, path: &str) {
    if !path.trim().is_empty() && !is_archive(path) {
        widgets::warning(ui, &t!("backup-path-ending"));
    }
}

fn backup_card(ui: &mut egui::Ui, here: &mut Here, st: &mut State, volumes: &[Volume]) {
    let f = &mut st.backup;
    widgets::form(ui, "backup-now", |ui| {
        widgets::row(ui, &t!("backup-row-target"), |ui| target_menu(ui, here, "backup-target", volumes, &mut st.drawers, &mut f.target));
        widgets::row(ui, &path_label(here), |ui| path_field(ui, here, &mut f.path, Pick::Save));
        widgets::row(ui, &t!("backup-row-files"), |ui| kit::segmented(ui, &[(Some(true), t!("backup-full")), (Some(false), t!("backup-changed"))], &mut f.full, true));
    });
    path_warning(ui, &f.path);
    ui.add_space(4.);
    let ready = f.target.clone().zip(f.full).filter(|_| is_archive(&f.path));
    ui.add_enabled_ui(ready.is_some(), |ui| {
        if here.primary(ui, "fs.backup.start", &t!("backup-now"), false) {
            if let Some((t, full)) = ready {
                here.change(t!("backup-started", target = t.text()), "fs.backup.start", json!({"volume": t.volume, "drawer": t.drawer, "path": f.path.trim(), "full": full}));
                st.reread = true;
            }
        }
    });
}

fn restore_card(ui: &mut egui::Ui, here: &mut Here, st: &mut State, volumes: &[Volume], list: &Backups) {
    let f = &mut st.restore;
    // It is read once its path is typed.
    f.contents.poll(here.conn);
    let mut typing = false;
    let known = f.contents.ok().cloned();
    widgets::form(ui, "restore-form", |ui| {
        widgets::row(ui, &path_label(here), |ui| typing = path_field(ui, here, &mut f.path, Pick::Open).has_focus());
        if f.asked.is_some() {
            widgets::row(ui, "", |ui| {
                ui.vertical(|ui| {
                    if let Some(c) = f.contents.show(ui) {
                        contents(ui, c);
                    }
                });
            });
        }
        widgets::row(ui, &t!("backup-restore-row-what"), |ui| {
            ui.add_enabled_ui(known.is_some(), |ui| {
                let shown = f.drawer.as_ref().map(|d| if d.is_empty() { t!("backup-restore-everything") } else { d.clone() }).unwrap_or_default();
                egui::ComboBox::from_id_salt("restore-what").width(260.).selected_text(chosen_or_prompt(&shown, shown.clone())).show_ui(ui, |ui| {
                    ui.selectable_value(&mut f.drawer, Some(String::new()), t!("backup-restore-everything"));
                    for d in known.iter().flat_map(|c| &c.drawers) {
                        ui.selectable_value(&mut f.drawer, Some(d.clone()), d);
                    }
                });
            });
        });
        widgets::row(ui, &t!("backup-restore-row-volume"), |ui| {
            let shown = f.volume.as_deref().map(|v| v.split(':').next().unwrap_or(v).to_string()).unwrap_or_default();
            egui::ComboBox::from_id_salt("restore-volume").width(260.).selected_text(chosen_or_prompt(&shown, shown.clone())).show_ui(ui, |ui| {
                // None again: a mirror then goes to the volumes named as PARC's.
                ui.selectable_value(&mut f.volume, None, chosen_or_prompt("", String::new()));
                for v in volumes {
                    ui.selectable_value(&mut f.volume, Some(v.name.clone()), v.name.split(':').next().unwrap_or(&v.name));
                }
            });
        });
        widgets::row(ui, &t!("backup-restore-row-existing"), |ui| {
            let items = [(Existing::Newer, t!("backup-restore-newer")), (Existing::Overwrite, t!("backup-restore-overwrite")), (Existing::Version, t!("backup-restore-version"))];
            kit::segmented(ui, &items, &mut f.existing, true)
        });
    });
    path_warning(ui, &f.path);
    let path = f.path.trim().to_string();
    if f.asked.as_ref().is_some_and(|a| *a != path) {
        f.asked = None;
        f.contents = Fetch::default();
        f.drawer = None;
    }
    if !typing && f.asked.is_none() && is_archive(&path) {
        f.contents.request(here.conn, "fs.backup.inspect", json!({"path": path}));
        f.asked = Some(path.clone());
    }
    ui.add_space(4.);
    let ready = known.is_some().then(|| Some((f.volume.clone()?, f.drawer.clone()?, f.existing))).flatten();
    ui.horizontal(|ui| {
        ui.add_enabled_ui(ready.is_some(), |ui| {
            if here.primary(ui, "fs.restore", &t!("backup-restore-button"), false) {
                if let Some((volume, drawer, existing)) = ready {
                    let what = target_of(&volume, &drawer).text();
                    let text = match existing {
                        Existing::Newer => t!("backup-restore-confirm-newer", target = what.as_str()),
                        Existing::Overwrite => t!("backup-restore-confirm-overwrite", target = what.as_str()),
                        Existing::Version => t!("backup-restore-confirm-version", target = what.as_str()),
                    };
                    let params = json!({"path": path, "volume": volume, "container": container(&drawer), "existing": existing.api()});
                    here.confirm(&t!("backup-restore-title"), text, &t!("backup-restore-confirm-button"), existing == Existing::Overwrite, t!("backup-restore-started", target = what.as_str()), vec![("fs.restore", params)]);
                    st.reread = true;
                }
            }
        });
        if here.button_when(ui, mirroring(list).is_none(), "fs.mirror.start", &t!("backup-mirror-button")) {
            st.mirror = Some(MirrorForm::default());
        }
    });
    if let Some(r) = &list.restored {
        let volume = r.volume.split(':').next().unwrap_or(&r.volume);
        match &r.problem {
            // A mirror may name many volumes.
            None => drop(ui.horizontal_top(|ui| {
                kit::lamp(ui, Some(style::ok(ui.visuals())));
                ui.add(egui::Label::new(t!("backup-restore-done", count = r.files, volume = volume, ago = kit::ago(r.finished, now_unix()))).wrap());
            })),
            // It may be long: it names a file and a folder.
            Some(why) => widgets::warning(ui, &t!("backup-restore-ended", count = r.files, why = why)),
        }
    }
}

/// What an archive holds.
fn contents(ui: &mut egui::Ui, c: &BackupContents) {
    let volume = c.volume.split(':').next().unwrap_or(&c.volume);
    let line = if c.full { t!("backup-restore-holds-full", volume = volume, when = kit::stamp(c.started), count = c.files) } else { t!("backup-restore-holds-changed", volume = volume, when = kit::stamp(c.started), count = c.files) };
    ui.label(line);
    if c.before > 0 {
        ui.label(t!("backup-restore-with-before", count = c.before));
    }
    for m in &c.missing {
        widgets::warning(ui, &t!("backup-restore-missing", path = m));
    }
}

fn schedules(ui: &mut egui::Ui, here: &mut Here, st: &mut State, list: &Backups) {
    let selected = list.jobs.iter().position(|j| st.job.as_ref() == Some(&target_of(&j.volume, &j.drawer)));
    let chosen = selected.and_then(|i| list.jobs.get(i));
    let (mut add, mut delete, mut edit, mut run) = (false, false, false, false);
    let mut flipped = None;
    let may = here.may("fs.backup.schedule.set");
    let buttons = |ui: &mut egui::Ui| {
        add = here.button(ui, "fs.backup.schedule.set", &t!("backup-schedule-add"));
        delete = here.button_when(ui, chosen.is_some(), "fs.backup.schedule.delete", &t!("backup-schedule-delete"));
        edit = here.button_when(ui, chosen.is_some(), "fs.backup.schedule.set", &t!("backup-schedule-edit"));
        run = here.button_when(ui, chosen.is_some(), "fs.backup.schedule.run", &t!("backup-run-now"));
    };
    let columns = [Col::new(t!("backup-col-on"), 52.), Col::new(t!("backup-col-target"), 200.), Col::new(t!("backup-col-schedule"), 230.), Col::new(t!("backup-col-last"), 170.), Col::rest(t!("backup-col-to"))];
    let clicked = frame::panel(ui, &t!("backup-schedules"), buttons, |ui| {
        Grid::new("backup-schedules", &columns).selected(selected).fit(200.).show(ui, list.jobs.len(), |r, c, ui| {
            let Some(j) = list.jobs.get(r) else { return };
            match c {
                0 => {
                    if kit::switch(ui, j.automatic, may).clicked() {
                        flipped = Some(j);
                    }
                }
                1 => drop(ui.label(widgets::strong(ui, target_of(&j.volume, &j.drawer).text()))),
                2 => drop(ui.label(schedule_text(j))),
                3 => last_run(ui, j, list),
                _ => drop(ui.add(egui::Label::new(RichText::new(&j.to).monospace()).truncate())),
            }
        })
    });
    if let Some(j) = clicked.row.and_then(|r| list.jobs.get(r)) {
        st.job = Some(target_of(&j.volume, &j.drawer));
    }
    if let Some(j) = flipped {
        let name = target_of(&j.volume, &j.drawer).text();
        let done = if j.automatic { t!("backup-schedule-off", target = name) } else { t!("backup-schedule-on", target = name) };
        here.change(done, "fs.backup.schedule.set", json!({"volume": j.volume, "drawer": j.drawer, "automatic": !j.automatic}));
        st.reread = true;
    }
    if add {
        st.schedule = Some(Schedule::default());
    }
    let Some(j) = chosen else { return };
    let t = target_of(&j.volume, &j.drawer);
    let params = json!({"volume": t.volume, "drawer": t.drawer});
    if delete {
        here.confirm(
            &t!("backup-schedule-delete-title"),
            t!("backup-schedule-delete-text", target = t.text()),
            &t!("file-service-delete-button"),
            true,
            t!("backup-schedule-deleted", target = t.text()),
            vec![("fs.backup.schedule.delete", params.clone())],
        );
        st.reread = true;
    }
    if edit {
        st.schedule = Some(Schedule::of(j));
    }
    if run {
        here.change(t!("backup-started", target = t.text()), "fs.backup.schedule.run", params);
        st.reread = true;
    }
}

fn last_run(ui: &mut egui::Ui, j: &BackupJob, list: &Backups) {
    if let Some(why) = &j.problem {
        kit::state(ui, Some(style::error(ui.visuals())), &t!("backup-could-not-start"));
        ui.response().on_hover_text(why);
        return;
    }
    match list.increments.iter().rev().find(|i| i.volume == j.volume && i.drawer == j.drawer) {
        None => drop(widgets::quiet(ui, t!("backup-never"))),
        Some(i) => made_state(ui, i, &kit::stamp(i.started)),
    }
}

/// How a backup went, by its lamp, beside `text`.
fn made_state(ui: &mut egui::Ui, i: &BackupMade, text: &str) {
    let v = ui.visuals();
    let lamp = match (i.finished, i.complete) {
        (None, _) => None,
        (Some(_), true) => Some(style::ok(v)),
        (Some(_), false) => Some(style::error(v)),
    };
    kit::state(ui, lamp, text);
}

fn made(ui: &mut egui::Ui, here: &mut Here, st: &mut State, list: &Backups) {
    let rows: Vec<&BackupMade> = list.increments.iter().rev().collect();
    let selected = rows.iter().position(|i| st.made == Some(i.id));
    let chosen = selected.and_then(|i| rows.get(i)).copied();
    let (mut delete, mut restore) = (false, false);
    let buttons = |ui: &mut egui::Ui| {
        delete = here.button_when(ui, chosen.is_some(), "fs.backup.increment.delete", &t!("backup-made-delete"));
        restore = ui.add_enabled(chosen.is_some_and(|i| i.here && is_archive(&i.to)), egui::Button::new(t!("backup-made-restore"))).clicked();
    };
    let columns = [
        Col::new(t!("backup-col-when"), 154.),
        Col::new(t!("backup-col-target"), 200.),
        Col::new(t!("backup-col-holds"), 90.),
        Col::new(t!("backup-col-count"), 64.).right(),
        Col::new(t!("backup-col-size"), 80.).right(),
        Col::new(t!("backup-col-result"), 150.),
        Col::rest(t!("backup-col-to")),
    ];
    let clicked = frame::panel(ui, &t!("backup-made"), buttons, |ui| {
        Grid::new("backups-made", &columns).selected(selected).fit(320.).show(ui, rows.len(), |r, c, ui| {
            let Some(i) = rows.get(r) else { return };
            match c {
                0 => drop(ui.label(kit::stamp(i.started))),
                1 => drop(ui.label(widgets::strong(ui, target_of(&i.volume, &i.drawer).text()))),
                2 => drop(ui.label(if i.full { t!("backup-full") } else { t!("backup-holds-changed") })),
                3 | 4 if i.finished.is_none() => {}
                3 => drop(ui.label(kit::count(i.files as f64))),
                4 => drop(ui.label(kit::bytes(i.bytes as f64))),
                5 => {
                    let text = match i.finished {
                        None => t!("backup-result-running"),
                        Some(_) if !i.complete => i.problem.clone(),
                        Some(_) if !i.here => t!("backup-result-gone"),
                        Some(_) => t!("backup-result-done"),
                    };
                    made_state(ui, i, &text);
                }
                _ => drop(ui.add(egui::Label::new(RichText::new(&i.to).monospace()).truncate())),
            }
        })
    });
    if let Some(i) = clicked.row.and_then(|r| rows.get(r)) {
        st.made = Some(i.id);
    }
    let Some(i) = chosen else { return };
    if delete {
        here.confirm(&t!("backup-made-delete-title"), t!("backup-made-delete-text", path = &i.to), &t!("file-service-delete-button"), true, t!("backup-made-deleted", path = &i.to), vec![("fs.backup.increment.delete", json!({"id": i.id}))]);
        st.reread = true;
    }
    if restore {
        st.restore = RestoreForm { path: i.to.clone(), ..RestoreForm::default() };
    }
}

fn mirror_dialog(ctx: &egui::Context, here: &mut Here, st: &mut State, list: &Backups) {
    let Some(f) = &mut st.mirror else { return };
    if f.started.poll(here.conn) {
        st.list.expire();
    }
    let mirror = f.mirror(list);
    // Until the list has the mirror just started, it is as one that begins.
    let working = f.started.loading() || f.started.ok().is_some() && mirror.is_none_or(|m| matches!(m.stage, MirrorStage::Finding | MirrorStage::Downloading));
    let mut open = true;
    let mut decision = None;
    let opened = !std::mem::replace(&mut f.shown, true);
    widgets::dialog(&t!("backup-mirror-title"), &mut open).default_width(480.).show(ctx, |ui| {
        widgets::form(ui, "backup-mirror", |ui| {
            widgets::row(ui, &t!("backup-mirror-row-paths"), |ui| {
                let paths = ui.add_enabled(!working, widgets::text_edit(&mut f.paths).hint_text(t!("backup-mirror-example")).desired_width(380.));
                if opened {
                    paths.request_focus();
                }
            });
        });
        if working {
            if let Some(m) = mirror.filter(|m| m.stage == MirrorStage::Downloading) {
                ui.add(egui::ProgressBar::new(m.bytes as f32 / m.all_bytes.max(1) as f32).corner_radius(style::RADIUS).text(downloaded(m)));
            } else {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(t!("backup-mirror-finding"));
                });
            }
        } else if let Some(why) = mirror.and_then(|m| m.problem.as_ref()) {
            widgets::warning(ui, why);
        } else if f.started.ok().is_none() && !f.paths.is_empty() {
            f.started.failure(ui);
        }
        ui.add_space(style::GAP);
        decision = widgets::dialog_buttons(ui, &t!("backup-mirror-start"), !working && !f.paths.trim().is_empty(), false);
    });
    if decision == Some(true) {
        let volume = st.restore.volume.as_deref().unwrap_or_default();
        f.started = Fetch::default();
        f.started.change(here.conn, t!("backup-mirror-started"), "fs.mirror.start", json!({"paths": f.paths, "volume": volume, "existing": st.restore.existing.api()}));
        return;
    }
    let restoring = mirror.is_some_and(|m| matches!(m.stage, MirrorStage::Restoring | MirrorStage::Ended));
    if decision.is_some() || !open {
        if working {
            cancel_mirror(here);
            st.reread = true;
        }
        st.mirror = None;
    } else if restoring {
        st.mirror = None;
    }
}

fn schedule_dialog(ctx: &egui::Context, here: &mut Here, st: &mut State, volumes: &[Volume]) {
    let Some(s) = &mut st.schedule else { return };
    let mut open = true;
    let mut decision = None;
    let (title, button) = if s.old { (t!("backup-schedule-edit-title"), t!("file-service-save-button")) } else { (t!("backup-schedule-add-title"), t!("file-service-add-button")) };
    widgets::dialog(&title, &mut open).default_width(520.).show(ctx, |ui| {
        widgets::form(ui, "backup-schedule", |ui| {
            widgets::row(ui, &t!("backup-row-target"), |ui| match &s.target {
                Some(t) if s.old => drop(ui.label(t.text())),
                Some(_) | None => target_menu(ui, here, "schedule-target", volumes, &mut st.drawers, &mut s.target),
            });
            widgets::row(ui, &path_label(here), |ui| match &s.elsewhere {
                Some(to) => drop(ui.label(to)),
                None => drop(path_field(ui, here, &mut s.path, Pick::Save).on_hover_text(t!("backup-path-date"))),
            });
            widgets::row(ui, &t!("backup-row-every"), |ui| {
                ui.add(widgets::text_edit(&mut s.every).desired_width(48.));
                kit::segmented(ui, &Unit::ALL.map(|u| (Some(u), u.text())), &mut s.unit, true)
            });
            widgets::row(ui, &t!("backup-row-start"), |ui| {
                ui.add(widgets::text_edit(&mut s.start).desired_width(64.).hint_text("2:00"));
                ui.label(t!("backup-row-stop"));
                ui.add(widgets::text_edit(&mut s.stop).desired_width(64.).hint_text("6:00"));
            });
            widgets::row(ui, &t!("backup-row-cycle"), |ui| {
                ui.add(widgets::text_edit(&mut s.cycle).desired_width(48.));
                widgets::quiet(ui, t!("backup-cycle-days"))
            });
        });
        path_warning(ui, &s.path);
        if [&s.start, &s.stop].iter().any(|t| !t.trim().is_empty() && !is_time(t)) {
            widgets::warning(ui, &t!("backup-time-format"));
        }
        ui.add_space(style::GAP);
        decision = widgets::dialog_buttons(ui, &button, s.params().is_some(), false);
    });
    if decision == Some(true) {
        if let Some((p, t)) = s.params().zip(s.target.clone()) {
            here.change(t!("backup-schedule-saved", target = t.text()), "fs.backup.schedule.set", p);
            st.job = Some(t);
            st.reread = true;
        }
    }
    if decision.is_some() || !open {
        st.schedule = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_schedule_is_saved_only_once_every_part_it_needs_is_typed() {
        let mut s = Schedule { target: Some(target_of("V:D:O", "Tom")), path: "/b/tom-{date}.tar.gz".into(), every: "1".into(), unit: Some(Unit::Days), cycle: "7".into(), ..Schedule::default() };
        assert_eq!(s.params(), Some(json!({"volume": "V:D:O", "drawer": "Tom", "path": "/b/tom-{date}.tar.gz", "hours": 24, "cycle": 7, "start": "", "stop": ""})));
        s.start = "25:00".into();
        assert_eq!(s.params(), None);
        s.start = "2:00".into();
        s.path = "/b/tom.zip".into();
        assert_eq!(s.params(), None);
        s.elsewhere = Some("Spare <FSBackup>".into());
        assert_eq!(s.params().and_then(|p| p.get("path").cloned()), None, "the Executive's own medium is left alone");
        s.every = "0".into();
        assert_eq!(s.params(), None);
    }

    #[test]
    fn a_drawers_name_is_quoted_so_that_the_server_takes_it_whole() {
        assert_eq!(container("Tom's A/B"), "Tom''s A'/B");
    }
}
