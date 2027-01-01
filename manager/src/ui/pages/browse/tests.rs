use super::transfer::*;
use super::*;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn entry() -> FileEntry {
    FileEntry {
        name: "Report".into(),
        version: Some(3),
        file_type: Some(2),
        created_on: Some(1_000_000_000),
        modified_on: Some(1_000_000_500),
        created_by: Some("Alice Ames:Engineering:Xerox".into()),
        temporary: Some(false),
        ..FileEntry::default()
    }
}

fn server(path: &[&str]) -> Place {
    Place::Server { volume: "Vol".into(), path: path.iter().map(|s| s.to_string()).collect() }
}

#[test]
fn a_file_type_is_read_as_a_number_in_any_xerox_base_or_by_name() {
    assert_eq!(parse_type("4353"), Ok(Some(4353)));
    assert_eq!(parse_type("10401B"), Ok(Some(4353)));
    assert_eq!(parse_type("1101H"), Ok(Some(4353)));
    assert_eq!(parse_type("text"), Ok(Some(2)));
    assert_eq!(parse_type(""), Ok(None));
    assert!(parse_type("9B").is_err());
}

#[test]
fn saving_attributes_sends_only_what_changed() {
    let mut a = Attributes::new(vec!["Plans".into(), "Report!3".into()], &entry());
    assert_eq!(a.params("Vol"), Ok(None), "nothing changed, nothing sent");
    a.name = "Final Report".into();
    a.modified_on = kit::stamp(1_100_000_000);
    a.file_type = "Unspecified".into();
    let p = a.params("Vol").unwrap().unwrap();
    assert_eq!(p, json!({"volume": "Vol", "path": ["Plans", "Report!3"], "name": "Final Report", "modifiedOn": 1_100_000_000, "type": 0}));
    a.created_on = "last week".into();
    assert!(a.params("Vol").is_err(), "a time that does not read is refused, not sent");
}

#[test]
fn a_pcfa_file_goes_in_with_its_own_attributes_and_a_plain_one_under_its_name() {
    let plans = ["Plans".to_string()];
    let pcfa = import_params("Vol", &plans, "Memo.pcfa", None, None, &[0x17, 0xEE, 0, 1]);
    assert_eq!(pcfa["format"], "pcfa");
    assert!(pcfa.get("name").is_none(), "a PCFA file names itself");
    let plain = import_params("Vol", &plans, "Memo.txt", None, None, b"%!PS");
    assert_eq!((plain["format"].as_str(), plain["name"].as_str(), &plain["path"]), (Some("raw"), Some("Memo.txt"), &json!(["Plans"])));
}

#[test]
fn a_plain_file_takes_the_type_its_suffix_has_in_globalview() {
    let plans = ["Plans".to_string()];
    assert_eq!(import_params("Vol", &plans, "Memo.txt", None, None, b"hi")["type"], 2);
    assert_eq!(import_params("Vol", &plans, "Sheet.XLS", None, None, b"hi")["type"], 257_034);
    assert!(import_params("Vol", &plans, "Notes", None, None, b"hi").get("type").is_none(), "no suffix, no type");
    assert!(import_params("Vol", &plans, "Memo.txt", None, None, &[0x17, 0xEE, 0, 1]).get("type").is_none(), "a PCFA file keeps its own type");
}

#[test]
fn trailing_bang_version_suffix_is_split_on_import() {
    let plans = ["Plans".to_string()];
    assert_eq!(split_version("test.txt!1"), ("test.txt", Some(1)));
    assert_eq!(split_version("test.txt!2"), ("test.txt", Some(2)));
    assert_eq!(split_version("test.txt!65534"), ("test.txt", Some(65534)));
    assert_eq!(split_version("test.txt!0"), ("test.txt!0", None));
    assert_eq!(split_version("test.txt!65535"), ("test.txt!65535", None));
    assert_eq!(split_version("test.txt!abc"), ("test.txt!abc", None));
    assert_eq!(split_version("!1"), ("!1", None));
    let p1 = import_params("Vol", &plans, "test.txt!1", None, None, b"one");
    assert_eq!((p1["name"].as_str(), p1["version"].as_u64(), p1["type"].as_u64()), (Some("test.txt"), Some(1), Some(2)));
    let p2 = import_params("Vol", &plans, "test.txt!2", None, None, b"two");
    assert_eq!((p2["name"].as_str(), p2["version"].as_u64(), p2["type"].as_u64()), (Some("test.txt"), Some(2), Some(2)));
}

#[test]
fn moving_items_plans_same_side_moves() {
    let host = Place::Host(PathBuf::from("/tmp/x"));
    let file = Item { key: "a.txt".into(), name: "a.txt".into(), folder: false, size: Size::Bytes(3), kind: "TXT file".into(), version: None, modified: None, pages: None, source: Source::Host("/tmp/x/a.txt".into()) };
    let remote = server_item(&entry(), false);
    assert!(matches!(plan_move(&host, &Place::Host(PathBuf::from("/tmp/y")), &file, FileFormat::Raw), Ok((_, Task::MoveLocal { .. }))));
    assert!(matches!(plan_move(&server(&["Plans"]), &server(&["Plans", "Sub"]), &remote, FileFormat::Raw), Ok((_, Task::Move { ref to_path, .. })) if to_path == &["Plans", "Sub"]));
    assert!(plan_move(&server(&["Plans"]), &host, &remote, FileFormat::Raw).is_err());
}

#[test]
fn a_folder_of_a_container_type_says_what_it_is() {
    let mut e = entry();
    e.is_directory = true;
    e.file_type = Some(4417);
    let item = server_item(&e, false);
    assert_eq!((item.kind.as_str(), item.folder), ("Mail Folder", true));
    e.file_type = Some(1);
    assert_eq!(server_item(&e, false).kind, "Folder");
    e.is_directory = false;
    e.file_type = Some(4353);
    assert_eq!(server_item(&e, false).kind, "Document");
}

#[test]
fn an_application_acts_as_a_file_and_copies_raw_as_a_folder_or_as_one_pcfa_application() {
    let mut e = entry();
    e.is_directory = true;
    e.name = "Calculator".into();
    e.file_type = Some(crate::file_types::APPLICATION);
    let app = server_item(&e, false);
    assert_eq!((app.kind.as_str(), app.folder, app.application()), ("Application", false, true), "it shows as an Application and doesn't open");
    let host = Place::Host(PathBuf::from("/tmp/x"));
    assert!(matches!(plan(&server(&["Plans"]), &host, &app, FileFormat::Raw), Ok((_, Task::ExportFolder { ref path, ref name, .. })) if path == &["Plans", app.key.as_str()] && name == "Calculator"), "raw: a folder of its files");
    assert!(matches!(plan(&server(&["Plans"]), &host, &app, FileFormat::Pcfa), Ok((_, Task::Export { format: FileFormat::Pcfa, .. }))), "NSInterop: one application");
    assert!(matches!(plan(&server(&["Plans"]), &server(&["Other"]), &app, FileFormat::Raw), Ok((_, Task::Copy { .. }))), "between volumes it stays an application");
}

#[test]
fn copies_between_the_panes_become_the_right_transfer() {
    let host = Place::Host(PathBuf::from("/tmp/x"));
    let file = Item { key: "a.txt".into(), name: "a.txt".into(), folder: false, size: Size::Bytes(3), kind: "TXT file".into(), version: None, modified: None, pages: None, source: Source::Host("/tmp/x/a.txt".into()) };
    let remote = server_item(&entry(), false);
    let mut folder = entry();
    folder.is_directory = true;
    folder.name = "Reports".into();
    let remote_folder = server_item(&folder, false);
    assert!(matches!(plan(&host, &server(&["Plans"]), &file, FileFormat::Raw), Ok((_, Task::Import { ref folder, .. })) if folder == &["Plans"]));
    assert!(matches!(plan(&server(&["Plans"]), &host, &remote, FileFormat::Raw), Ok((_, Task::Export { ref path, format: FileFormat::Raw, .. })) if path == &["Plans", "Report!3"]));
    assert!(matches!(plan(&server(&["Plans"]), &host, &remote_folder, FileFormat::Raw), Ok((_, Task::Export { format: FileFormat::Pcfa, .. }))), "a folder always leaves as PCFA");
    assert!(matches!(plan(&server(&["Plans"]), &server(&["Other", "Sub"]), &remote, FileFormat::Raw), Ok((_, Task::Copy { ref to_path, .. })) if to_path == &["Other", "Sub"]));
    assert!(matches!(plan(&host, &host, &file, FileFormat::Raw), Ok((_, Task::Local { .. }))));
    let mut host_folder = file.clone();
    host_folder.folder = true;
    assert!(matches!(plan(&host, &server(&["Plans"]), &host_folder, FileFormat::Raw), Ok((_, Task::Folder { ref folder, .. })) if folder == &["Plans"]), "a folder of this computer is made on the server, then filled");
}

#[test]
fn a_copy_into_a_volumes_top_is_refused_in_that_pane() {
    let mut st = State::default();
    let dir = std::env::temp_dir().join(format!("browse-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.txt"), b"abc").unwrap();
    st.left.go(Place::Host(dir.clone()));
    st.right.go(server(&[]));
    st.left.selected.insert("a.txt".into());
    st.transfer(Side::Left);
    assert!(st.transfers.waiting() == 0);
    assert!(st.right.error.is_some());
    st.right.go(server(&["Plans"]));
    st.transfer(Side::Left);
    assert_eq!(st.transfers.waiting(), 1);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn clicks_select_as_finder_and_explorer_do() {
    let order: Vec<String> = ["a", "b", "c", "d"].iter().map(|s| s.to_string()).collect();
    let (mut sel, mut anchor) = (BTreeSet::new(), None);
    click_select(&mut sel, &mut anchor, &order, "b", false, false);
    click_select(&mut sel, &mut anchor, &order, "d", false, true);
    assert_eq!(sel.iter().map(String::as_str).collect::<Vec<_>>(), ["b", "c", "d"]);
    click_select(&mut sel, &mut anchor, &order, "c", true, false);
    assert_eq!(sel.iter().map(String::as_str).collect::<Vec<_>>(), ["b", "d"]);
}

#[test]
fn the_address_bar_and_up_walk_a_volume_folder_by_folder() {
    let at = typed_place(&server(&["X"]), "Plans/Reports", &[]).unwrap();
    assert_eq!(at, server(&["Plans", "Reports"]));
    assert_eq!(at.parent(), Some(server(&["Plans"])));
    assert_eq!(server(&[]).parent(), None);
    assert_eq!(crumbs(&at, &[]).len(), 3, "the volume, then each folder");
    assert_eq!(at.drop_folder(), Some(("Vol".into(), vec!["Plans".into(), "Reports".into()])));
    assert_eq!(server(&[]).drop_folder(), None);
}

#[test]
fn a_pcfa_file_is_told_from_a_plain_one_by_its_seal() {
    assert_eq!(FileFormat::sniff(&[0x17, 0xEE]), FileFormat::Pcfa);
    assert_eq!(FileFormat::sniff(b"%!PS"), FileFormat::Raw);
    assert_eq!(entry().path_name(), "Report!3");
}

#[test]
fn folders_of_this_computer_copy_whole_and_delete_whole() {
    let root = std::env::temp_dir().join(format!("browse-local-{}", std::process::id()));
    let (from, into) = (root.join("Plans"), root.join("Out"));
    std::fs::create_dir_all(from.join("Sub")).unwrap();
    std::fs::create_dir_all(&into).unwrap();
    std::fs::write(from.join("a.txt"), b"abc").unwrap();
    std::fs::write(from.join("Sub").join("b.txt"), b"de").unwrap();
    let made = copy_local(&from, &into).unwrap().made;
    assert_eq!(std::fs::read(made.join("Sub").join("b.txt")).unwrap(), b"de");
    let again = copy_local(&from, &into).unwrap().made;
    assert_eq!(again.file_name().unwrap(), "Plans (1)", "a second copy never lands on the first");
    assert!(copy_local(&from, &from.join("Sub")).is_err(), "a folder is not copied into itself");
    let items: Vec<Item> = [made.clone(), again.clone()].iter().map(|p| host_item(p)).collect();
    assert!(remove_local(&items).is_empty());
    assert!(!made.exists() && !again.exists());
    std::fs::remove_dir_all(&root).unwrap();
}

/// A pane pair on this computer: `names` at the left, nothing at the right.
fn panes(tag: &str, names: &[&str]) -> (State, PathBuf) {
    let root = std::env::temp_dir().join(format!("browse-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(root.join("Left")).unwrap();
    std::fs::create_dir_all(root.join("Right")).unwrap();
    for name in names {
        std::fs::create_dir_all(root.join("Left").join(name)).unwrap();
    }
    let mut st = State::default();
    st.left.go(Place::Host(root.join("Left")));
    st.right.go(Place::Host(root.join("Right")));
    st.focus = Side::Left;
    st.pane_rects = [egui::Rect::from_min_max(egui::pos2(0., 0.), egui::pos2(400., 600.)), egui::Rect::from_min_max(egui::pos2(401., 0.), egui::pos2(800., 600.))];
    (st, root)
}

/// One frame in which `events` happen.
fn frame(ctx: &egui::Context, events: Vec<egui::Event>, dropped: &[&Path], mut run: impl FnMut(&egui::Context)) {
    #[derive(Debug)]
    struct File(PathBuf);
    impl egui::DroppedFile for File {
        fn path(&self) -> &Path {
            &self.0
        }

        fn bytes(&self) -> Result<Vec<u8>, String> {
            std::fs::read(&self.0).map_err(|e| e.to_string())
        }
    }
    let mut input = egui::RawInput { events, screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800., 600.))), ..Default::default() };
    input.dropped_files = dropped.iter().map(|p| std::sync::Arc::new(File(p.to_path_buf())) as _).collect();
    ctx.run_ui(input, |ui| run(ui.ctx())).textures_delta.clear();
}

fn press(st: &mut State, key: egui::Key, modifiers: egui::Modifiers) {
    let ctx = egui::Context::default();
    frame(&ctx, vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }], &[], |ctx| keys::handle(ctx, st));
}

fn selected(st: &State, side: Side) -> Vec<&str> {
    st.pane(side).selected.iter().map(String::as_str).collect()
}

#[test]
fn the_arrow_keys_move_the_selection_of_the_last_used_pane_and_shift_extends_it() {
    use egui::{Key, Modifiers};
    let (mut st, root) = panes("arrows", &["a", "b", "c", "d"]);
    press(&mut st, Key::ArrowDown, Modifiers::NONE);
    press(&mut st, Key::ArrowDown, Modifiers::NONE);
    assert_eq!(selected(&st, Side::Left), ["b"]);
    press(&mut st, Key::ArrowDown, Modifiers::SHIFT);
    press(&mut st, Key::ArrowDown, Modifiers::SHIFT);
    assert_eq!(selected(&st, Side::Left), ["b", "c", "d"]);
    press(&mut st, Key::ArrowUp, Modifiers::SHIFT);
    assert_eq!(selected(&st, Side::Left), ["b", "c"], "the end that moves is the one last reached");
    press(&mut st, Key::Home, Modifiers::NONE);
    assert_eq!(selected(&st, Side::Left), ["a"]);
    assert!(selected(&st, Side::Right).is_empty(), "the other pane keeps still");
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn enter_opens_the_folder_selected_and_going_up_selects_the_folder_left() {
    use egui::{Key, Modifiers};
    let (mut st, root) = panes("enter", &["a", "b"]);
    press(&mut st, Key::End, Modifiers::NONE);
    press(&mut st, Key::Enter, Modifiers::NONE);
    assert_eq!(st.left.place, Place::Host(root.join("Left").join("b")));
    press(&mut st, Key::Backspace, Modifiers::NONE);
    assert_eq!((&st.left.place, selected(&st, Side::Left)), (&Place::Host(root.join("Left")), vec!["b"]));
    press(&mut st, Key::ArrowUp, Modifiers::COMMAND);
    assert_eq!((&st.left.place, selected(&st, Side::Left)), (&Place::Host(root.clone()), vec!["Left"]));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn enter_on_a_file_opens_it_to_be_read_and_copies_nothing() {
    let (mut st, root) = panes("enter-file", &[]);
    std::fs::write(root.join("Left").join("a.txt"), b"abc").unwrap();
    st.left.relist();
    press(&mut st, egui::Key::ArrowDown, egui::Modifiers::NONE);
    press(&mut st, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!((selected(&st, Side::Left), st.transfers.waiting()), (vec!["a.txt"], 0));
    assert_eq!(st.reading.as_ref().and_then(preview::Reading::opening), Some("a.txt"));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_folder_an_application_or_part_of_a_file_is_not_opened_to_be_read() {
    let of = |e: FileEntry| preview::readable(&server_item(&e, false));
    assert!(of(entry()));
    assert!(!of(FileEntry { is_directory: true, ..entry() }));
    assert!(!of(FileEntry { is_directory: true, file_type: Some(file_types::APPLICATION), ..entry() }));
    assert!(!of(FileEntry { incomplete: Some(crate::model::Incomplete { number: 1, runs: vec![(0, 3)], pages: 9, last_part: true }), ..entry() }));
}

#[test]
fn a_file_far_too_large_is_refused_before_it_is_read() {
    let mut item = server_item(&entry(), false);
    item.size = Size::Bytes(1 << 40);
    item.source = Source::Host("/no/such/file".into());
    let why = preview::Reading::new(Side::Left, Place::Host("/".into()), &item).err().unwrap();
    assert_eq!(why, t!("file-manager-preview-too-large", name = "Report", most = "16.8 MB"));
}

#[test]
fn the_arrows_walk_icons_by_row_and_column() {
    use keys::{Layout, Step};
    let l = Layout { count: 8, columns: 3, rows: 2 };
    assert_eq!(l.step(Some(1), Step::RowDown), Some(4));
    assert_eq!(l.step(Some(5), Step::RowDown), Some(7), "a short last row takes the end");
    assert_eq!(l.step(Some(7), Step::RowDown), Some(7));
    assert_eq!(l.step(Some(2), Step::RowUp), Some(2));
    assert_eq!(l.step(Some(2), Step::Next), Some(3));
    assert_eq!(l.step(Some(7), Step::PageUp), Some(4));
    assert_eq!(l.step(None, Step::RowUp), Some(7));
    assert_eq!(Layout { count: 0, columns: 0, rows: 0 }.step(None, Step::First), None);
}

#[test]
fn the_list_scrolls_only_as_far_as_the_row_reached_needs() {
    assert_eq!(keys::reveal(100., 200., 150., 170.), 100., "in view already");
    assert_eq!(keys::reveal(100., 200., 40., 60.), 40.);
    assert_eq!(keys::reveal(100., 200., 300., 320.), 120.);
}

#[test]
fn files_dropped_go_into_the_pane_the_pointer_is_over_after_the_drop() {
    let (mut st, root) = panes("drop", &["a"]);
    let file = root.join("Left").join("a");
    let ctx = egui::Context::default();
    // Last heard of over the left pane, before the drag began elsewhere.
    frame(&ctx, vec![egui::Event::PointerMoved(egui::pos2(20., 300.))], &[], |ctx| drop::dropped_files(ctx, &mut st));
    frame(&ctx, Vec::new(), &[&file], |ctx| drop::dropped_files(ctx, &mut st));
    assert_eq!(st.transfers.waiting(), 0, "not known yet where they were dropped");
    frame(&ctx, vec![egui::Event::PointerMoved(egui::pos2(799., 590.))], &[], |ctx| drop::dropped_files(ctx, &mut st));
    assert_eq!((st.focus, st.transfers.waiting()), (Side::Right, 1), "the far edge of the right pane is the right pane");
    assert!(st.dropped.is_none());
    std::fs::remove_dir_all(&root).unwrap();
}

fn volumes(names: &[&str]) -> Vec<Volume> {
    names.iter().map(|n| serde_json::from_value(json!({"name": n, "state": "Online", "drawers": 0, "filling": []})).unwrap()).collect()
}

#[test]
fn a_volume_folder_is_shown_and_typed_as_xerox_software_writes_it() {
    let vols = volumes(&["Aqua:Home:Xerox", "Cyan:Home:Xerox"]);
    let at = Place::Server { volume: "Aqua:Home:Xerox".into(), path: vec!["Boot".into(), "Services!2".into()] };
    let names: Vec<String> = crumbs(&at, &vols).into_iter().map(|(n, _)| n).collect();
    assert_eq!(names, ["[Aqua]", "<Boot>", "Services>"]);
    assert_eq!(at.folder_text(), "[Aqua]<Boot>Services>");
    let there = Place::Server { volume: "Cyan:Home:Xerox".into(), path: vec!["Boot".into(), "Alto".into()] };
    assert_eq!(typed_place(&at, "[Cyan]<Boot>Alto>", &vols), Ok(there.clone()), "another volume");
    assert_eq!(typed_place(&there, "<Boot>Alto", &vols), Ok(there.clone()), "the same volume when none is named");
    assert_eq!(typed_place(&Place::Host("/".into()), "[cyan]<Boot>Alto>", &vols), Ok(there));
    assert!(typed_place(&at, "[Teal]<Boot>", &vols).is_err());
}

#[test]
fn volumes_of_one_name_in_two_domains_are_shown_with_their_domains() {
    let vols = volumes(&["Aqua:Home:Xerox", "Aqua:Work:Xerox"]);
    let work = Place::Server { volume: "Aqua:Work:Xerox".into(), path: Vec::new() };
    assert_eq!(crumbs(&work, &vols)[0].0, "[Aqua:Work:Xerox]");
    assert_eq!(typed_place(&work, "[Aqua:Work:Xerox]", &vols), Ok(work.clone()));
    assert_eq!(typed_place(&work, "[Aqua]", &vols), Ok(work.clone()), "the pane's own comes first");
}

#[test]
fn a_version_is_changed_in_the_inspector_and_one_out_of_range_is_not_sent() {
    let mut a = Attributes::new(vec!["Plans".into(), "Report!3".into()], &entry());
    a.version = "7".into();
    assert_eq!(a.params("Vol").unwrap().unwrap(), json!({"volume": "Vol", "path": ["Plans", "Report!3"], "version": 7}));
    for wrong in ["0", "65535", "two"] {
        a.version = wrong.into();
        assert!(a.params("Vol").is_err(), "{wrong}");
    }
}

#[test]
fn a_file_is_shown_without_its_version_suffix_and_addressed_with_it() {
    let item = server_item(&entry(), false);
    assert_eq!((item.name.as_str(), item.key.as_str(), item.version), ("Report", "Report!3", Some(3)));
    assert_eq!(item_path(&server(&["Plans"]), &item), "[Vol]<Plans>Report");
    let here = host_item(Path::new("/x/AltoD0.eb!2"));
    assert_eq!((here.name.as_str(), here.key.as_str(), here.version), ("AltoD0.eb", "AltoD0.eb!2", Some(2)), "on this computer too");
    let mut folder = entry();
    folder.is_directory = true;
    assert_eq!(folder.path_name(), "Report!3", "a second folder of the name needs its version");
    folder.version = Some(1);
    assert_eq!(folder.path_name(), "Report");
    folder.name = "Report!3".into();
    assert_eq!(folder.path_name(), "Report!3!1", "a name that ends as a version does is not taken for one");
}

#[test]
fn a_copy_keeps_the_times_and_permissions_of_files_and_folders() {
    let root = std::env::temp_dir().join(format!("browse-times-{}", std::process::id()));
    std::fs::create_dir_all(root.join("Plans")).unwrap();
    std::fs::create_dir_all(root.join("Out")).unwrap();
    let file = root.join("Plans").join("C++ notes, 1985.cm");
    std::fs::write(&file, b"abc").unwrap();
    let then = UNIX_EPOCH + Duration::from_secs(486_000_000);
    std::fs::File::options().write(true).open(&file).unwrap().set_modified(then).unwrap();
    let mut mode = std::fs::metadata(&file).unwrap().permissions();
    mode.set_readonly(true);
    std::fs::set_permissions(&file, mode).unwrap();
    std::fs::File::open(root.join("Plans")).unwrap().set_modified(then).unwrap();
    let copy = copy_local(&root.join("Plans"), &root.join("Out")).unwrap();
    let copied = std::fs::metadata(copy.made.join("C++ notes, 1985.cm")).expect("under its own name");
    assert_eq!((copied.modified().unwrap(), copied.permissions().readonly()), (then, true));
    assert_eq!(std::fs::metadata(&copy.made).unwrap().modified().unwrap(), then);
    assert!(then < SystemTime::now());
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_move_never_lands_on_a_file_already_there() {
    let (_, root) = panes("move", &[]);
    let (from, into) = (root.join("Left").join("a.txt"), root.join("Right"));
    std::fs::write(&from, b"new").unwrap();
    std::fs::write(into.join("a.txt"), b"old").unwrap();
    assert_eq!(move_local(&from, &into), Ok(into.join("a (1).txt")));
    assert_eq!((std::fs::read(into.join("a.txt")).unwrap(), std::fs::read(into.join("a (1).txt")).unwrap()), (b"old".to_vec(), b"new".to_vec()));
    assert!(!from.exists());
    std::fs::remove_dir_all(&root).unwrap();
}

#[cfg(unix)]
#[test]
fn what_cannot_be_read_is_listed_and_reported_never_left_out_in_silence() {
    let (_, root) = panes("unreadable", &["Plans"]);
    let plans = root.join("Left").join("Plans");
    std::fs::write(plans.join("a.txt"), b"abc").unwrap();
    std::os::unix::fs::symlink("/nowhere", plans.join("gone")).unwrap();
    let names: Vec<String> = list_host(&plans).unwrap().into_iter().map(|i| i.name).collect();
    assert!(names.contains(&"gone".to_string()));
    let copy = copy_local(&plans, &root.join("Right")).unwrap();
    assert_eq!((copy.left_out.len(), copy.left_out[0].file.clone()), (1, plans.join("gone")));
    assert!(copy.made.join("a.txt").exists(), "the rest is copied");
    assert!(move_local(&plans, &root.join("Right").join("Plans").join("a.txt")).is_err());
    assert!(plans.join("a.txt").exists(), "nothing is taken away that was not copied");
    std::fs::remove_dir_all(&root).unwrap();
}

// --- against a real server ---

#[path = "../../../../tests/common/mod.rs"]
pub(in crate::ui::pages) mod common;

/// The file manager on a real server, drawn frame after frame.
struct Live {
    _server: std::sync::Arc<drongo::server::Server>,
    conn: crate::fleet::Connection,
    ctx: egui::Context,
    st: State,
    /// As the settings have it.
    save_as: FileFormat,
}

/// What a server shows of a file, its path without version suffixes.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Seen {
    path: String,
    version: Option<u32>,
    file_type: Option<u64>,
    created: Option<i64>,
    size: Option<u64>,
}

const VOLUME: &str = "Drongo:Drongo:Xerox";

impl Live {
    /// With the drawers IO and Backup.
    fn new(tag: &str) -> Live {
        let (server, address, session) = common::server(tag, drongo::api::caller::Scope::Admin);
        let endpoint = crate::client::Endpoint::with_session(address, session);
        let mut client = crate::client::Client::new(endpoint.clone());
        for drawer in ["IO", "Backup"] {
            client.call("fs.drawer.add", json!({"volume": VOLUME, "name": drawer, "owner": "Alice Ames", "pageLimit": 0})).unwrap();
        }
        let conn = crate::fleet::Connection::open("A".into(), endpoint, Duration::from_secs(60), std::sync::Arc::new(|| {}));
        let mut live = Live { _server: server, conn, ctx: egui::Context::default(), st: State::default(), save_as: FileFormat::Raw };
        live.run("the server's answers", |l| l.conn.snapshot().is_some_and(|s| s.whoami.is_some() && s.volumes.is_some()));
        live
    }

    fn frame(&mut self) {
        let Some(snap) = self.conn.snapshot() else { return };
        let volumes = snap.volumes.clone().unwrap_or_default();
        let mut kept = kit::Kept { searches: Vec::new(), save_as: self.save_as };
        let (mut pending, mut confirm, mut actions, mut finder) = (Vec::new(), None, Default::default(), Default::default());
        let mut here = Here::new(&mut self.conn, snap, &mut pending, &mut confirm, &mut actions, &mut kept, &mut finder, Vec::new());
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200., 800.))), ..Default::default() };
        let st = &mut self.st;
        self.ctx.run_ui(input, |ui| show(ui, &mut here, st, &volumes)).textures_delta.clear();
    }

    fn run(&mut self, what: &str, mut until: impl FnMut(&Live) -> bool) {
        let start = std::time::Instant::now();
        loop {
            self.frame();
            if until(self) {
                return;
            }
            assert!(start.elapsed() < Duration::from_secs(60), "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Copy everything at `from` to `to`.
    fn copy(&mut self, from: Place, to: Place) {
        self.st.left.go(from);
        self.st.right.go(to);
        self.run("the listing", |l| !l.st.visible(Side::Left).is_empty());
        self.st.left.selected = self.st.visible(Side::Left).into_iter().map(|i| i.key).collect();
        self.st.transfer(Side::Left);
        self.run("the copies", |l| !l.st.transfers.under_way());
        assert_eq!(self.st.transfers.failures(), Vec::<String>::new());
    }

    /// Every file under a server folder.
    fn tree(&self, folder: &str) -> BTreeSet<Seen> {
        let mut client = crate::client::Client::new(self.conn.endpoint.clone());
        let mut found = BTreeSet::new();
        let mut folders = vec![(folder.to_string(), String::new())];
        while let Some((path, shown)) = folders.pop() {
            let list: Vec<FileEntry> = crate::model::parse("fs.browse", client.call("fs.browse", json!({"volume": VOLUME, "path": path})).unwrap()).unwrap();
            for e in list {
                if e.is_directory {
                    folders.push((format!("{path}/{}", e.path_name()), format!("{shown}{}>", e.name)));
                } else {
                    found.insert(Seen { path: format!("{shown}{}", e.name), version: e.version, file_type: e.file_type, created: e.created_on, size: e.size });
                }
            }
        }
        found
    }
}

/// Folders of an old machine's files, 400 in all, as the museums keep them:
/// versions, names of a folder beside those of a file, read-only, old dates.
fn old_files(root: &Path) -> BTreeSet<Seen> {
    let mut all = BTreeSet::new();
    for f in 0..20 {
        let folder = if f % 5 == 0 { format!("Cedar{f}.dm!1_") } else { format!("Cedar{f}") };
        let inside = if f % 4 == 0 { format!("{folder}/Top") } else { folder.clone() };
        let dir = root.join(&inside);
        std::fs::create_dir_all(&dir).unwrap();
        for n in 0..20_u32 {
            let (name, version) = (format!("File{}.txt", n / 2), n % 2 + 1);
            let host = if version == 1 { name.clone() } else { format!("{name}!{version}") };
            let bytes = vec![b'x'; (n as usize * 997 + f * 31) % 20_000 + 1];
            let created = 486_000_000 + i64::from(n) * 1000;
            let path = dir.join(host);
            std::fs::write(&path, &bytes).unwrap();
            let file = std::fs::File::options().write(true).open(&path).unwrap();
            file.set_modified(UNIX_EPOCH + Duration::from_secs(created as u64)).unwrap();
            let mut mode = file.metadata().unwrap().permissions();
            mode.set_readonly(true);
            file.set_permissions(mode).unwrap();
            all.insert(Seen { path: format!("{}>{name}", inside.replace('/', ">")), version: Some(version), file_type: Some(2), created: Some(created), size: Some(bytes.len() as u64) });
        }
    }
    all
}

#[test]
fn hundreds_of_files_in_folders_arrive_whole_and_go_from_drawer_to_drawer_and_back() {
    let root = std::env::temp_dir().join(format!("browse-hundreds-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (tree, out) = (root.join("Tree"), root.join("Out"));
    std::fs::create_dir_all(&out).unwrap();
    let sent = old_files(&tree);
    assert_eq!(sent.len(), 400);
    let mut live = Live::new("browse-hundreds");
    live.copy(Place::Host(tree), Place::on_server(VOLUME, "IO"));
    assert_eq!(live.tree("IO"), sent, "name, version, type, date and size of each");
    live.copy(Place::on_server(VOLUME, "IO"), Place::on_server(VOLUME, "Backup"));
    assert_eq!(live.tree("Backup"), sent, "the copies between drawers");
    live.copy(Place::on_server(VOLUME, "Backup/Cedar1"), Place::Host(out.clone()));
    let saved = std::fs::metadata(out.join("File0.txt")).unwrap();
    assert!([486_000_000, 486_001_000].contains(&modified_on(&saved).unwrap()), "saved with the date it was created");
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn one_type_is_set_on_every_file_selected_and_folders_keep_theirs() {
    let mut live = Live::new("browse-types");
    let mut client = crate::client::Client::new(live.conn.endpoint.clone());
    for name in ["a", "b", "c"] {
        client.call("fs.file.put", json!({"volume": VOLUME, "path": "IO", "format": "raw", "name": name, "data": "eA=="})).unwrap();
    }
    client.call("fs.folder.add", json!({"volume": VOLUME, "path": "IO", "name": "Folder"})).unwrap();
    live.st.right.go(Place::on_server(VOLUME, "IO"));
    live.run("the listing", |l| l.st.visible(Side::Right).len() == 4);
    let chosen = live.st.visible(Side::Right).into_iter().filter(|i| i.name != "c").collect::<Vec<_>>();
    live.st.types.set(VOLUME, &["IO".into()], &chosen, 4353);
    live.run("the types", |l| !l.st.types.busy());
    let types: Vec<(String, Option<u64>)> = live.tree("IO").into_iter().map(|f| (f.path, f.file_type)).collect();
    assert_eq!(types, [("a".into(), Some(4353)), ("b".into(), Some(4353)), ("c".into(), Some(0))]);
}

/// A download of the PARC archive in `dir`, its folder names in lower case.
fn download(dir: &Path) {
    std::fs::create_dir_all(dir.join("top/sub")).unwrap();
    for (path, bytes) in [("top/DLion.germ!9", "germ"), ("top/sub/Notes.txt!2", "notes"), ("Unlisted.txt", "mine"), ("top/sub/Read.me", "read me")] {
        std::fs::write(dir.join(path), bytes).unwrap();
    }
    std::fs::write(
        dir.join("MANIFEST.tsv"),
        "top/DLion.germ!9\tBinary\t4\t13-Jun-86 16:55:50 PST\tAtkinson.pa\t4\tok\tx\ntop/sub/Notes.txt!2\tBravo\t5\t28-Feb-1985 01:29:27 PST\tUNKNOWN\t5\tok\tx\n",
    )
    .unwrap();
    std::fs::write(dir.join("dircase.tsv"), "\t[Cyan]<Cedar6.1>\ntop\t[Cyan]<Cedar6.1>Top>\ntop/sub\t[Cyan]<Cedar6.1>Top>SubDir>\n").unwrap();
}

/// A file's path, version, type and the date it was created.
type Recorded = (String, Option<u32>, Option<u64>, Option<i64>);

/// What a server holds of the download, under `folder`, without the dates of the two
/// files nothing is recorded of.
fn seen(live: &Live, folder: &str) -> Vec<Recorded> {
    live.tree(folder).into_iter().map(|s| (s.path.clone(), s.version, s.file_type, s.created.filter(|_| !["Unlisted.txt", "Read.me"].iter().any(|n| s.path.ends_with(n))))).collect()
}

#[test]
fn files_imported_with_a_manifest_and_dircase_take_what_they_say_and_the_two_stay_behind() {
    let root = std::env::temp_dir().join(format!("browse-manifest-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dir = root.join("cedar6.1");
    download(&dir);
    let mut live = Live::new("browse-manifest");
    let inside = |under: &str| {
        vec![
            (format!("{under}Top>DLion.germ"), Some(9), Some(4101), Some(519_094_550)),
            (format!("{under}Top>sub>Notes.txt"), Some(2), Some(4226), Some(478_434_567)),
            (format!("{under}Top>sub>Read.me"), Some(1), Some(0), None),
            (format!("{under}Unlisted.txt"), Some(1), Some(2), None),
        ]
    };
    // What is in the folder, dropped together with the two files.
    live.st.right.go(Place::on_server(VOLUME, "IO"));
    let files: Vec<PathBuf> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
    live.st.take_in(Side::Right, &files);
    live.run("the drop", |l| !l.st.transfers.under_way());
    assert_eq!(live.st.transfers.failures(), Vec::<String>::new());
    assert_eq!(seen(&live, "IO"), inside(""));
    let mut client = crate::client::Client::new(live.conn.endpoint.clone());
    let list: Vec<FileEntry> = crate::model::parse("fs.browse", client.call("fs.browse", json!({"volume": VOLUME, "path": "IO/Top"})).unwrap()).unwrap();
    let germ = list.iter().find(|e| e.name == "DLion.germ").unwrap();
    assert_eq!(germ.created_by.as_deref(), Some("Atkinson.pa::"));
    // The folder itself, which takes its own name from dircase.tsv too.
    live.copy(Place::Host(root.clone()), Place::on_server(VOLUME, "Backup"));
    assert_eq!(seen(&live, "Backup"), inside("Cedar6.1>"));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn either_file_applies_alone_its_bad_lines_are_reported_and_one_that_is_not_an_archives_is_copied() {
    let root = std::env::temp_dir().join(format!("browse-half-manifest-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    download(&root);
    let mut tr = Transfers::default();
    let among = |tr: &mut Transfers| {
        let (items, archive) = tr.archive_among(list_host(&root).unwrap(), None);
        (items.into_iter().map(|i| i.key).collect::<BTreeSet<_>>(), archive)
    };
    let names = |n: &[&str]| n.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>();
    let known = |a: &Option<std::sync::Arc<crate::archive_facts::Archive>>| a.as_ref().map(|a| (a.file(&root.join("top/DLion.germ!9")).is_some(), a.folder(&root.join("top")).is_some()));

    std::fs::rename(root.join("dircase.tsv"), root.join("aside")).unwrap();
    let (sent, archive) = among(&mut tr);
    assert_eq!((sent, known(&archive)), (names(&["top", "Unlisted.txt", "aside"]), Some((true, false))));

    std::fs::rename(root.join("aside"), root.join("dircase.tsv")).unwrap();
    std::fs::write(root.join("MANIFEST.tsv"), "name\tversion\n").unwrap();
    let (sent, archive) = among(&mut tr);
    assert_eq!((sent, known(&archive)), (names(&["top", "Unlisted.txt", "MANIFEST.tsv"]), Some((false, true))));
    assert_eq!(tr.failures(), Vec::<String>::new());

    std::fs::write(root.join("dircase.tsv"), "nonsense\ntop\t[Cyan]<Cedar6.1>Top>\n").unwrap();
    among(&mut tr);
    assert_eq!(tr.failures().len(), 1);
    assert!(tr.failures()[0].starts_with("Read dircase.tsv: 1 line"), "{:?}", tr.failures());

    let (alone, _) = tr.archive_among(vec![host_item(&root.join("dircase.tsv"))], None);
    assert_eq!(alone.len(), 1, "picked by itself, it is copied");
    std::fs::remove_dir_all(&root).unwrap();
}

// --- floppies ---

/// Made by `floppy::tests` in Drongo: the germ, Memo, the folder Big with
/// Letter in it, and the file Split in two parts, as if from two floppies.
const OFFICE: &[u8] = include_bytes!("../../../../../src/floppy/office.imd");

/// Made there too: FTP.BOOT;3 and Big.sources;4, in two parts, in the folder
/// XAVIER, Sort.run;1 in the folder Sources there, Peek.run;1 and ;2; and the
/// folder Big as Star copies it to a floppy.
const LISP: &[u8] = include_bytes!("../../../../../src/floppy/lisp.imd");
const STAR: &[u8] = include_bytes!("../../../../../src/floppy/star.imd");

/// A server, and a folder of this computer with the floppies and an empty
/// folder Out.
fn with_floppy(tag: &str) -> (Live, PathBuf) {
    let root = std::env::temp_dir().join(format!("browse-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("Out")).unwrap();
    for (name, image) in [("office.imd", OFFICE), ("lisp.imd", LISP), ("star.imd", STAR)] {
        std::fs::write(root.join(name), image).unwrap();
    }
    (Live::new(&format!("browse-{tag}")), root)
}

impl Live {
    fn names(&self, side: Side) -> Vec<String> {
        self.st.visible(side).iter().map(Item::shown_name).collect()
    }

    /// Double-click the item `key` of the left pane.
    fn open(&mut self, key: &str) {
        let item = self.st.visible(Side::Left).into_iter().find(|i| i.key == key).unwrap();
        open_item(&mut self.st, Side::Left, &item);
    }

    /// Copy the item `key` of the left pane to `to`, where `shown` is seen
    /// then.
    fn copy_one(&mut self, key: &str, to: &Place, shown: &[&str]) {
        self.st.right.go(to.clone());
        self.st.left.selected = [key.to_string()].into();
        self.frame();
        self.st.transfer(Side::Left);
        self.run("the copy", |l| !l.st.transfers.under_way());
        assert_eq!(self.st.transfers.failures(), Vec::<String>::new());
        self.run(&format!("{shown:?}"), |l| l.names(Side::Right) == shown);
    }

    fn call(&self, method: &str, params: Value) -> Value {
        crate::client::Client::new(self.conn.endpoint.clone()).call(method, params).unwrap()
    }
}

#[test]
fn a_xerox_floppy_opens_as_a_folder_that_takes_nothing() {
    let (mut live, root) = with_floppy("floppy-open");
    std::fs::write(root.join("dos.img"), vec![0; 368_640]).unwrap();
    live.st.left.go(Place::Host(root.clone()));
    live.open("office.imd");
    live.run("the floppy", |l| !l.st.visible(Side::Left).is_empty());
    assert_eq!(live.names(Side::Left), ["Big", "Germ", "Memo", "Split [0..0]", "Split [1..1]"]);
    live.open("Big");
    assert_eq!(live.names(Side::Left), ["Letter"]);
    let place = live.st.left.place.clone();
    assert_eq!(place.folder_text(), root.join("office.imd").join("Big").display().to_string());
    assert_eq!(typed_place(&place, &place.folder_text(), &[]), Ok(place));
    // Nothing goes in, nothing is taken away.
    live.st.take_in(Side::Left, &[root.join("dos.img")]);
    assert_eq!(live.st.transfers.waiting(), 0);
    assert_eq!(live.st.left.error.take(), Some("A floppy is read-only.".into()));
    live.st.left.selected = ["Letter".to_string()].into();
    copy_selected(&live.ctx.clone(), &mut live.st, Side::Left, true);
    assert!(live.st.clipboard.is_none(), "cut");
    live.st.left.go_up();
    live.st.left.go_up();
    assert_eq!((live.st.left.place.clone(), selected(&live.st, Side::Left)), (Place::Host(root.clone()), vec!["office.imd"]));
    // Another system's says so, where it is.
    live.open("dos.img");
    live.run("the message", |l| l.st.left.error.is_some());
    assert_eq!((live.st.left.place.clone(), live.st.left.error.clone()), (Place::Host(root.clone()), Some("dos.img is not a Xerox floppy.".into())));
    assert_eq!(live.st.transfers.waiting(), 0, "it is not copied instead");
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_file_from_several_floppies_is_whole_in_the_volume_with_its_last_part() {
    let (mut live, root) = with_floppy("floppy-volume");
    let (io, backup) = (Place::on_server(VOLUME, "IO"), Place::on_server(VOLUME, "Backup"));
    // The image can be in a volume too.
    live.st.left.go(Place::Host(root.clone()));
    live.copy_one("office.imd", &backup, &["office.imd"]);
    live.st.left.go(backup.clone());
    live.run("the drawer", |l| !l.st.visible(Side::Left).is_empty());
    live.open("office.imd!1");
    live.run("the floppy", |l| l.names(Side::Left).len() == 5);
    live.copy_one("Split (2)", &io, &["Split [1..1]"]);
    let row = live.st.visible(Side::Right).remove(0);
    assert_eq!((row.incomplete(), row.kind.as_str(), row.version, row.size), (true, "Incomplete", None, Size::Pages(1)));
    assert!(live.tree("IO").is_empty(), "seen by the file manager alone");
    // Moved to another drawer and joined there.
    let to = Place::on_server(VOLUME, "Backup");
    live.st.transfer_to(Side::Right, io.clone(), to, vec![row], true);
    live.run("the move", |l| !l.st.transfers.under_way() && l.st.visible(Side::Right).is_empty());
    assert_eq!(live.st.transfers.failures(), Vec::<String>::new());
    live.copy_one("Split", &backup, &["office.imd", "Split"]);
    let split = live.tree("Backup").into_iter().find(|f| f.path == "Split").unwrap();
    assert_eq!((split.version, split.size), (Some(1), Some(1000)));
    // A folder arrives with what is in it.
    live.copy_one("Big", &io, &["Big"]);
    assert_eq!(live.tree("IO").into_iter().map(|f| (f.path, f.size)).collect::<Vec<_>>(), [("Big>Letter".to_string(), Some(1501))]);
    // So does one file from inside the folder.
    live.open("Big");
    live.copy_one("Letter", &io, &["Big", "Letter"]);
    let letter = live.tree("IO").into_iter().find(|f| f.path == "Letter").unwrap();
    assert_eq!((letter.file_type, letter.size), (Some(4353), Some(1501)));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_file_from_several_floppies_is_put_together_on_either_side() {
    let (mut live, root) = with_floppy("floppy-host");
    let (out, io) = (root.join("Out"), Place::on_server(VOLUME, "IO"));
    let floppy = Place::Floppy { image: floppy::Image::Host(root.join("office.imd")), path: Vec::new() };
    live.st.left.go(floppy.clone());
    live.run("the floppy", |l| !l.st.visible(Side::Left).is_empty());
    live.copy_one("Split", &Place::Host(out.clone()), &["Split.incomplete [0..0]"]);
    // From this computer to a volume, and from there back to be finished.
    live.st.left.go(Place::Host(out.clone()));
    live.copy_one("Split.incomplete", &io, &["Split [0..0]"]);
    std::fs::remove_file(out.join("Split.incomplete")).unwrap();
    live.st.left.go(floppy);
    live.run("the floppy", |l| !l.st.visible(Side::Left).is_empty());
    live.copy_one("Split (2)", &Place::Host(out.clone()), &["Split.incomplete [1..1]"]);
    live.st.left.go(io.clone());
    live.run("the drawer", |l| !l.st.visible(Side::Left).is_empty());
    live.copy_one("Split (1)", &Place::Host(out.clone()), &["Split"]);
    assert_eq!(std::fs::read(out.join("Split")).unwrap().len(), 1000);
    // Deleted from the drawer by its number.
    let row = live.st.visible(Side::Left).remove(0);
    live.call("fs.file.delete", server_params(VOLUME, &["IO".into()], &row));
    assert_eq!(live.call("fs.browse", json!({"volume": VOLUME, "path": "IO", "incomplete": true})), json!([]));
    std::fs::remove_dir_all(&root).unwrap();
}

impl Live {
    /// Open a floppy of `root` in the left pane.
    fn insert(&mut self, root: &Path, image: &str) {
        self.st.left.go(Place::Floppy { image: floppy::Image::Host(root.join(image)), path: Vec::new() });
        self.run("the floppy", |l| !l.st.visible(Side::Left).is_empty());
    }
}

#[test]
fn a_floppys_file_names_give_their_folders_and_versions() {
    let (mut live, root) = with_floppy("floppy-names");
    live.insert(&root, "lisp.imd");
    let rows = |l: &Live| l.st.visible(Side::Left).iter().map(|i| (i.shown_name(), i.folder, i.version)).collect::<Vec<_>>();
    assert_eq!(rows(&live), [("XAVIER".into(), true, None), ("Germ".into(), false, None), ("Peek.run".into(), false, Some(1)), ("Peek.run".into(), false, Some(2))]);
    live.open("XAVIER");
    assert_eq!(rows(&live), [("Sources".into(), true, None), ("Big.sources [0..0]".into(), false, Some(4)), ("Big.sources [1..1]".into(), false, Some(4)), ("FTP.BOOT".into(), false, Some(3))]);
    live.open("Sources");
    assert_eq!(rows(&live), [("Sort.run".into(), false, Some(1))]);

    // To a volume, where a folder there already takes the files.
    let io = Place::on_server(VOLUME, "IO");
    live.call("fs.folder.add", json!({"volume": VOLUME, "path": "IO", "name": "Xavier"}));
    live.st.left.go_up();
    live.st.left.go_up();
    live.copy_one("XAVIER", &io, &["Xavier"]);
    live.copy_one("Peek.run!2", &io, &["Xavier", "Peek.run"]);
    let mut stored: Vec<_> = live.tree("IO").into_iter().map(|f| (f.path, f.version, f.size)).collect();
    stored.sort();
    assert_eq!(stored, [("Peek.run".to_string(), Some(2), Some(301)), ("Xavier>Big.sources".into(), Some(4), Some(1000)), ("Xavier>FTP.BOOT".into(), Some(3), Some(400)), ("Xavier>Sources>Sort.run".into(), Some(1), Some(500))]);

    // To this computer, twice: the second copy goes in the same folder.
    let out = root.join("Out");
    live.copy_one("XAVIER", &Place::Host(out.clone()), &["XAVIER"]);
    live.copy_one("XAVIER", &Place::Host(out.clone()), &["XAVIER"]);
    let mut made: Vec<String> = std::fs::read_dir(out.join("XAVIER")).unwrap().flatten().map(|e| e.file_name().into_string().unwrap()).collect();
    made.sort();
    assert_eq!(made, ["Big (1).sources", "Big.sources", "FTP (1).BOOT", "FTP.BOOT", "Sources"]);
    assert_eq!(std::fs::read(out.join("XAVIER/Big.sources")).unwrap().len(), 1000);
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn what_star_copied_to_a_floppy_is_a_folder_that_is_copied_like_any_other() {
    let (mut live, root) = with_floppy("floppy-star");
    live.insert(&root, "star.imd");
    assert_eq!(live.names(Side::Left), ["Big"]);
    assert_eq!(live.st.visible(Side::Left)[0].modified, None, "Star doesn't say");
    live.copy_one("Big", &Place::on_server(VOLUME, "IO"), &["Big"]);
    live.open("Big");
    assert_eq!(live.names(Side::Left), ["Letter"]);
    let letter = live.tree("IO").into_iter().next().unwrap();
    assert_eq!((letter.path.as_str(), letter.file_type, letter.size), ("Big>Letter", Some(4353), Some(1501)));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn files_leave_as_pcfa_until_the_settings_say_plain() {
    assert_eq!(crate::saved::Settings::default().save_as, FileFormat::Pcfa);
    let mut live = Live::new("save-as");
    live.save_as = FileFormat::Pcfa;
    let out = std::env::temp_dir().join(format!("drongo-manager-save-as-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).unwrap();
    live.call("fs.file.put", json!({"volume": VOLUME, "path": "IO", "name": "Memo", "data": crate::base64::encode(b"hello")}));
    live.st.left.go(Place::on_server(VOLUME, "IO"));
    live.run("the drawer", |l| !l.st.visible(Side::Left).is_empty());
    let key = live.st.visible(Side::Left).remove(0).key;
    live.copy_one(&key, &Place::Host(out.clone()), &["Memo.VP"]);
    let memo = drongo::pcfa::parse(&std::fs::read(out.join("Memo.VP")).unwrap()).unwrap();
    assert_eq!((memo.name.as_slice(), memo.data.as_slice()), (b"Memo".as_slice(), b"hello".as_slice()));
    live.save_as = FileFormat::Raw;
    live.copy_one(&key, &Place::Host(out.clone()), &["Memo", "Memo.VP"]);
    assert_eq!(std::fs::read(out.join("Memo")).unwrap(), b"hello");
    std::fs::remove_dir_all(&out).unwrap();
}

#[test]
fn a_file_from_a_floppy_is_saved_plain_or_as_pcfa_as_the_toolbar_says() {
    let (mut live, root) = with_floppy("floppy-pcfa");
    let out = Place::Host(root.join("Out"));
    live.st.left.go(Place::Floppy { image: floppy::Image::Host(root.join("office.imd")), path: Vec::new() });
    live.run("the floppy", |l| !l.st.visible(Side::Left).is_empty());
    live.copy_one("Memo", &out, &["Memo"]);
    assert_eq!(std::fs::read(root.join("Out/Memo")).unwrap().len(), 300);
    live.save_as = FileFormat::Pcfa;
    live.copy_one("Memo", &out, &["Memo", "Memo.VP"]);
    let memo = drongo::pcfa::parse(&std::fs::read(root.join("Out/Memo.VP")).unwrap()).unwrap();
    assert_eq!((memo.name.as_slice(), memo.data.len()), (b"Memo".as_slice(), 300));
    live.copy_one("Germ", &out, &["Germ.VP", "Memo", "Memo.VP"]);
    std::fs::remove_dir_all(&root).unwrap();
}

/// The drawer Xerox's Star upgrade instructions have sites make.
#[test]
fn files_go_in_and_out_of_a_drawer_named_with_an_asterisk_and_no_other_drawer_gets_them() {
    let root = std::env::temp_dir().join(format!("browse-asterisk-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (tree, out) = (root.join("Tree"), root.join("Out"));
    std::fs::create_dir_all(tree.join("Forms")).unwrap();
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(tree.join("Forms").join("Memo"), b"star").unwrap();
    let mut live = Live::new("browse-asterisk");
    let mut client = crate::client::Client::new(live.conn.endpoint.clone());
    for drawer in ["*STAR Samples", "STAR Samples", "XSTAR Samples"] {
        client.call("fs.drawer.add", json!({"volume": VOLUME, "name": drawer, "owner": "Alice Ames", "pageLimit": 0})).unwrap();
    }
    live.copy(Place::Host(tree), Place::on_server(VOLUME, "*STAR Samples"));
    assert_eq!(live.tree("*STAR Samples").into_iter().map(|f| f.path).collect::<Vec<_>>(), ["Forms>Memo"]);
    assert!(live.tree("STAR Samples").is_empty() && live.tree("XSTAR Samples").is_empty());
    // As its address is written in the bar.
    let (_, path) = xerox_path::read("[Drongo]<*STAR Samples>Forms>");
    live.copy(Place::Server { volume: VOLUME.into(), path }, Place::Host(out.clone()));
    assert_eq!(std::fs::read(out.join("Memo")).unwrap(), b"star");
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn both_application_and_system_application_show_as_files_and_open_as_folders() {
    for (file_type, expected_kind) in [(file_types::APPLICATION, "Application"), (file_types::SYSTEM_APPLICATION, "System Application")] {
        let e = FileEntry {
            key: Some("Tool!1".into()),
            name: "Tool".into(),
            is_directory: true,
            file_type: Some(file_type),
            version: Some(1),
            number_of_children: Some(2),
            ..FileEntry::default()
        };
        let item = server_item(&e, false);
        assert!(!item.folder, "type {file_type} must render as a file");
        assert!(item.application(), "type {file_type} must be recognized as an application");
        assert!(!preview::readable(&item), "type {file_type} is not directly readable");
        assert_eq!(item.kind, expected_kind);
        assert_eq!(server(&["Apps"]).opened(&item), None, "double-click does not enter application");
        assert_eq!(server(&["Apps"]).inside(&item.key), server(&["Apps", "Tool!1"]), "Open as Folder enters application folder");
    }
    // Live server: create a System Application (4423) with a child file and browse inside it.
    let mut live = Live::new("browse-sys-app");
    let mut client = crate::client::Client::new(live.conn.endpoint.clone());
    client.call("fs.drawer.add", json!({"volume": VOLUME, "name": "Apps", "owner": "Alice Ames", "pageLimit": 0})).unwrap();
    let app = drongo::pcfa::Item {
        name: b"SysTool".to_vec(),
        file_type: 4423,
        is_dir: true,
        children: vec![drongo::pcfa::Item { name: b"code.bin".to_vec(), file_type: 4101, data: b"abc".to_vec(), ..Default::default() }],
        ..Default::default()
    };
    let bytes = drongo::pcfa::write(&app, 3_000_000_000);
    client.call("fs.file.put", json!({"volume": VOLUME, "path": ["Apps"], "format": "pcfa", "data": crate::base64::encode(&bytes)})).unwrap();
    live.st.left.go(Place::Server { volume: VOLUME.into(), path: vec!["Apps".into()] });
    live.run("Apps listed", |l| !l.st.visible(Side::Left).is_empty());
    let app_item = live.st.visible(Side::Left).remove(0);
    assert!(!app_item.folder, "folder=true for {app_item:?}");
    assert!(app_item.application(), "application()=false for {app_item:?}");
    assert_eq!(app_item.kind, "System Application", "item={app_item:?}");
    // Open as Folder navigates inside and displays its child.
    live.st.left.go(live.st.left.place.inside(&app_item.key));
    live.run("SysTool contents", |l| l.st.visible(Side::Left).iter().any(|i| i.name == "code.bin"));
}

#[test]
fn odd_filenames_with_slashes_asterisks_percent2a_and_xccs_icons_survive_manager_roundtrip() {
    let root = std::env::temp_dir().join(format!("browse-odd-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let out = root.join("Out");
    std::fs::create_dir_all(&out).unwrap();
    let mut live = Live::new("browse-odd-names");
    let mut client = crate::client::Client::new(live.conn.endpoint.clone());
    client.call("fs.drawer.add", json!({"volume": VOLUME, "name": "Art", "owner": "Alice Ames", "pageLimit": 0})).unwrap();
    client.call("fs.drawer.add", json!({"volume": VOLUME, "name": "ArtCopy", "owner": "Alice Ames", "pageLimit": 0})).unwrap();

    // Folder with forward slash, asterisk, and literal %2A.
    let made = client.call("fs.folder.add", json!({"volume": VOLUME, "path": ["Art"], "name": "12/19 *Art* %2A"})).unwrap();
    let folder_key = made["key"].as_str().unwrap().to_string();

    // Quick Art-style document with leading XCCS icon prefix + space + colon, type 4353.
    let raw_name = b"\xff\xfe\x9f\xff\xefO\xff\xf0\xe8\xff\x00 Xerox Modern font: Quick Art".to_vec();
    let doc = drongo::pcfa::Item { name: raw_name.clone(), file_type: 4353, data: b"modern-font".to_vec(), ..Default::default() };
    let pcfa_bytes = drongo::pcfa::write(&doc, 3_000_000_000);
    client.call("fs.file.put", json!({"volume": VOLUME, "path": ["Art", &folder_key], "format": "pcfa", "data": crate::base64::encode(&pcfa_bytes)})).unwrap();

    // Open the folder containing `/` in the manager and copy the file to ArtCopy and to host disk as PCFA.
    let src_place = Place::Server { volume: VOLUME.into(), path: vec!["Art".into(), folder_key.clone()] };
    live.st.left.go(src_place.clone());
    live.run("odd folder listed", |l| !l.st.visible(Side::Left).is_empty());
    let file_item = live.st.visible(Side::Left).remove(0);
    assert!(file_item.name.contains("Xerox Modern font: Quick Art"));

    // Inspector editing only file type must NOT send `name` (so raw XCCS prefix and leading space stay intact).
    let Source::Server(ref entry) = file_item.source else {
        assert!(matches!(file_item.source, Source::Server(_)), "expected server entry");
        return;
    };
    let mut attrs = Attributes::new(server_path(&["Art".into(), folder_key.clone()], &file_item.key), entry);
    attrs.file_type = "Text".into();
    let params = attrs.params(VOLUME).unwrap().unwrap();
    assert!(params.get("name").is_none(), "editing type must not clobber raw Xerox name: {params}");

    let dest_place = Place::Server { volume: VOLUME.into(), path: vec!["ArtCopy".into()] };
    live.copy(src_place.clone(), dest_place);
    let copied: Vec<FileEntry> = crate::model::parse("fs.browse", client.call("fs.browse", json!({"volume": VOLUME, "path": ["ArtCopy"]})).unwrap()).unwrap();
    assert_eq!(copied.len(), 1);
    assert_eq!(copied[0].file_type, Some(4353));
    let copied_pcfa = client.call("fs.file.get", json!({"volume": VOLUME, "path": ["ArtCopy", copied[0].path_name()], "format": "pcfa"})).unwrap();
    let copied_parsed = drongo::pcfa::parse(&crate::base64::decode(copied_pcfa["data"].as_str().unwrap()).unwrap()).unwrap();
    assert_eq!(copied_parsed.name, raw_name);
    assert_eq!(copied_parsed.file_type, 4353);
    assert_eq!(copied_parsed.data, b"modern-font");

    live.save_as = FileFormat::Pcfa;
    live.copy(src_place, Place::Host(out.clone()));
    let saved = std::fs::read_dir(&out).unwrap().next().unwrap().unwrap().path();
    let parsed = drongo::pcfa::parse(&std::fs::read(saved).unwrap()).unwrap();
    assert_eq!(parsed.name, raw_name);
    assert_eq!(parsed.file_type, 4353);
    assert_eq!(parsed.data, b"modern-font");
    let _ = std::fs::remove_dir_all(&root);
}
