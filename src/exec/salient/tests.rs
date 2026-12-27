use super::super::Context;
use super::*;
use crate::prefix::Prefix;
use crate::xns::salient::Executives as _;

const ADMIN: &str = "Tom Sawyer";
const HOST: [u8; 6] = [2, 0, 0xaa, 0, 0, 7];

fn from() -> Addr {
    Addr { net: [0, 0, 0, 1], host: HOST, socket: 3000 }
}

/// A server with an administrator, and an Executive of the Clearinghouse
/// Service's logged on and enabled.
struct Desktop {
    server: Arc<Server>,
    x: Executives,
    handle: u32,
}

impl Desktop {
    fn new(tag: &str) -> Desktop {
        let d = std::env::temp_dir().join(format!("drongo-forms-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let p = Prefix::open(&d).unwrap();
        crate::genesis::for_tests(&p);
        p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
        let server = Server::start(p).unwrap();
        let _ = server.run_service(Service::Clearinghouse);
        let user = Name::parse(ADMIN, &server.chs.default);
        crate::xns::add_user(&server.chs, &user, "fence", None, "").unwrap();
        let scope = crate::chs::Scope::Domain(user.organization.clone(), user.domain.clone());
        server.chs.set_acl(&scope, crate::chs::AccessList::Administrators, &user, true).unwrap();
        let x = Executives(Arc::downgrade(&server));
        let c = x.connect(from(), crate::xns::salient::Caller::GlobalView).unwrap();
        let me = Desktop { server, x, handle: c.handle };
        assert_eq!(me.ask(Ask::Commands), Told::Done(Code::BadCredentials), "nothing before Logon");
        assert_eq!(me.ask(Ask::Logon { user: user.clone(), password: "wrong".into() }), Told::Done(Code::BadCredentials));
        assert_eq!(me.ask(Ask::Logon { user, password: "fence".into() }), Told::Done(Code::Normal));
        let n = c.services.iter().position(|s| s.kind == "Clearinghouse Service").unwrap();
        assert_eq!(me.ask(Ask::Service(n)), Told::Done(Code::Normal));
        assert_eq!(me.execute("Add User"), Told::Done(Code::Unavailable), "not before Enable");
        assert_eq!(me.execute("Enable"), Told::Done(Code::Normal));
        me
    }

    fn ask(&self, a: Ask) -> Told {
        self.x.ask(from(), self.handle, a).unwrap().recv_timeout(Duration::from_secs(20)).unwrap()
    }

    fn execute(&self, name: &str) -> Told {
        let Told::Commands { server, service } = self.ask(Ask::Commands) else { panic!("no commands") };
        let at = |v: &[Offered]| v.iter().position(|c| c.name == name);
        let (servers, command) = at(&server).map(|n| (true, n)).or(at(&service).map(|n| (false, n))).unwrap_or_else(|| panic!("no {name}"));
        self.ask(Ask::Execute { help: false, server: servers, command })
    }

    /// Start the form, and wait for the command to end.
    fn start(&self, filled: Vec<Filled>) {
        assert_eq!(self.ask(Ask::Verify(filled.clone())), Told::Done(Code::Normal));
        assert_eq!(self.ask(Ask::Results(filled)), Told::Done(Code::Normal));
        assert!(matches!(self.ask(Ask::Visibilities), Told::Commands { .. }));
    }

    fn name(&self, object: &str) -> Name {
        Name::parse(object, &self.server.chs.default)
    }
}

fn text(id: u32, t: &str) -> Filled {
    Filled { id, value: Value::Text(t.into()) }
}

fn name(id: u32, n: Name) -> Filled {
    Filled { id, value: Value::Name(n) }
}

/// Answers the choice asked with the item called `item`.
fn choose(told: &Told, item: &str) -> Ask {
    let Told::Page { items, all: false, .. } = told else { panic!("{told:?}") };
    let Kind::Choice { items: all, .. } = &items[0].kind else { panic!("{items:?}") };
    let at = all.iter().position(|a| a == item).unwrap_or_else(|| panic!("no {item} in {all:?}"));
    Ask::Special(Filled { id: items[0].id, value: Value::Choice(Some(at)) })
}

fn labels(t: &Told) -> Vec<&str> {
    let Told::Page { items, .. } = t else { panic!("not a form: {t:?}") };
    items.iter().map(|i| i.label.as_str()).collect()
}

/// Rule: Xerox's form runs the Executive's own command, in the domain of
/// the name on the form.
#[test]
fn add_user_adds_the_user_on_the_form() {
    let d = Desktop::new("adduser");
    let form = d.execute("Add User");
    assert_eq!(labels(&form), ["Name", "Password", "Retype Password", "Description", "Home File Service", "Use Add Alias command to add aliases."]);
    let huck = d.name("Huckleberry Finn");
    let filled = |again: &str| vec![name(0, huck.clone()), text(1, "raft"), text(2, again), text(3, "River"), name(4, Name::default())];
    assert!(matches!(d.ask(Ask::Verify(filled("boat"))), Told::Wrong { item: 2, .. }), "the passwords differ");
    d.start(filled("raft"));
    assert!(d.server.chs.check_password(&huck, "raft"));
    let (_, w) = d.server.chs.retrieve_item(&huck, crate::chs::property::USER).unwrap();
    assert_eq!(crate::chs::item_string(&w).as_deref(), Some("River"));
}

/// Rule: the items after a special one hold what the object named there
/// has, and follow it when it changes.
#[test]
fn change_workstation_shows_the_workstation_named_and_changes_it() {
    use crate::chs::workstation::{Workaround, Workstation};
    let d = Desktop::new("change");
    for (n, processor, workarounds) in [("Dolphin", [0, 0, 0, 0, 0x50, 0x7d], vec![Workaround::HideClearinghouse]), ("Sun", [8, 0, 0x20, 0, 0, 1], vec![])] {
        crate::xns::add_workstation(&d.server.chs, &d.name(n), "").unwrap();
        d.server.chs.set_workstation(&d.name(n), [0; 4], &Workstation { processor: Some(processor), workarounds, clock: None }).unwrap();
    }
    let form = d.execute("Change Workstation");
    assert!(matches!(form, Told::Page { all: false, .. }));
    assert_eq!(labels(&form), ["Name"]);
    let more = d.ask(Ask::Special(name(0, d.name("Dolphin"))));
    assert_eq!(labels(&more), ["Network Number", "Processor Number", "Description", "Workarounds", "Offset from the server's clock"]);
    let Told::Page { items, all: true, rc: Code::Confirm, .. } = more else { panic!("{more:?}") };
    assert_eq!(items[1].kind, Kind::Host { default: Some([0, 0, 0, 0, 0x50, 0x7d]) });
    let Told::Page { items, .. } = d.ask(Ask::Changed { all: vec![name(0, d.name("Dolphin"))], item: name(0, d.name("Sun")) }) else { panic!("no items") };
    assert_eq!(items[1].kind, Kind::Host { default: Some([8, 0, 0x20, 0, 0, 1]) });
    let on: Vec<bool> = Workaround::ALL.iter().map(|w| *w == Workaround::AdvertiseAsSalient).collect();
    let filled = |net| {
        let on = Value::Choices(Clone::clone(&on));
        vec![name(0, d.name("Sun")), Filled { id: 1, value: Value::Network(net) }, Filled { id: 2, value: Value::Host([8, 0, 0x20, 0, 0, 2]) }, text(3, "Lab"), Filled { id: 4, value: on }]
    };
    assert!(matches!(d.ask(Ask::Verify(filled(0))), Told::Wrong { item: 1, .. }), "a processor number needs its network's");
    d.start(filled(7));
    let is = d.server.chs.workstation(&d.name("Sun")).unwrap();
    assert_eq!(is, Workstation { processor: Some([8, 0, 0x20, 0, 0, 2]), workarounds: vec![Workaround::AdvertiseAsSalient], clock: None });
}

/// The words of what a user's or group's property says.
fn described(d: &Desktop, n: &Name, prop: u32) -> Option<String> {
    crate::chs::item_string(&d.server.chs.retrieve_item(n, prop).ok()?.1)
}

/// Rule: the box on Add Group makes the group moderated, and Change Group
/// Access takes only a moderated group's moderators.
#[test]
fn a_group_is_added_moderated_when_its_box_is_on() {
    use crate::chs::property::{MODERATORS, USER_GROUP};
    let d = Desktop::new("moderated");
    let tick = |id, on: &[bool]| Filled { id, value: Value::Choices(on.to_vec()) };
    let moderated = |n: &Name| d.server.chs.properties(n).unwrap().1.contains(&MODERATORS);
    for (n, on) in [("Crew", true), ("Readers", false)] {
        assert_eq!(labels(&d.execute("Add Group")), ["Name", "Description", ""]);
        d.start(vec![name(0, d.name(n)), text(1, "A group"), tick(2, &[on])]);
        assert_eq!(described(&d, &d.name(n), USER_GROUP).as_deref(), Some("A group"));
        assert_eq!(moderated(&d.name(n)), on, "{n}");
    }
    d.execute("Change Group Access");
    let access = |n: &str| vec![name(0, d.name(n)), name(1, d.name(ADMIN)), tick(2, &[true, false]), tick(3, &[true])];
    assert_eq!(d.ask(Ask::Verify(access("Crew"))), Told::Done(Code::Normal));
    assert!(matches!(d.ask(Ask::Verify(access("Readers"))), Told::Wrong { item: 3, .. }));
}

/// Rule: GlobalView's menus hold so many commands under a first word, and
/// it stops when there are more; the kinds of service and host share one.
#[test]
fn no_group_of_commands_is_longer_than_globalviews_menu() {
    let d = Desktop::new("menus");
    let mut term = crate::exec::term::Script::typing("");
    let mut s = Session::new(d.server.clone(), &mut term, "test".into(), true);
    for service in Service::ALL {
        s.context = Some(Context::Service(service));
        let (server, own) = commands(&s);
        for list in [server, own] {
            let first = |b: &Button| b.name.split(' ').next().unwrap_or("").to_string();
            for b in &list {
                let n = list.iter().filter(|o| first(o) == first(b)).count();
                assert!(n <= MENU, "{service:?}: {n} commands start with {}", first(b));
            }
        }
    }
}

/// Rule: the form's Service Type chooses the Executive's command.
#[test]
fn a_service_is_added_changed_and_shown_by_its_type() {
    use crate::chs::property::{BOOT_SERVICE, MAIL_SERVICE};
    let d = Desktop::new("kinds");
    assert_eq!(d.execute("Service Manual Registration"), Told::Done(Code::Normal));
    let form = d.execute("Add Service");
    assert_eq!(labels(&form)[1..], ["Name", "Service Type", "Network Number", "Processor Number", "Description"]);
    let pick = |form: &Told, kind: &str| {
        let Told::Page { items, .. } = form else { panic!("not a form: {form:?}") };
        let (id, n) = items.iter().find_map(|i| match &i.kind {
            Kind::Choice { items, .. } => Some((i.id, items.iter().position(|k| k == kind)?)),
            _ => None,
        }).unwrap_or_else(|| panic!("no {kind}: {items:?}"));
        Filled { id, value: Value::Choice(Some(n)) }
    };
    let at = |id| [Filled { id, value: Value::Network(7) }, Filled { id: id + 1, value: Value::Host([2, 0, 0, 0, 0, 9]) }];
    let boot = d.name("Boot");
    let filled = [vec![name(1, boot.clone()), pick(&form, "Boot Service")], at(3).to_vec(), vec![text(5, "Boots")]].concat();
    d.start(filled);
    assert_eq!(described(&d, &boot, BOOT_SERVICE).as_deref(), Some("Boots"));
    assert_eq!(described(&d, &boot, MAIL_SERVICE), None);

    assert_eq!(d.execute("Service Manual Registration"), Told::Done(Code::Normal), "it is for one command");
    let form = d.execute("Change Service");
    let more = d.ask(Ask::Special(name(1, boot.clone())));
    let Told::Page { items, .. } = &more else { panic!("{more:?}") };
    assert!(matches!(&items[2].kind, Kind::Text { default, .. } if default == "Boots"), "{items:?}");
    d.start([vec![pick(&form, "Boot Service"), name(1, boot.clone())], at(2).to_vec(), vec![text(4, "Loads")]].concat());
    assert_eq!(described(&d, &boot, BOOT_SERVICE).as_deref(), Some("Loads"));
    assert_eq!(labels(&d.execute("List Hosts")), ["Pattern", "Host Type"]);
    assert_eq!(labels(&d.execute("Show Host")), ["Name", "Host Type"]);
}

/// Rule: every item of a form answers something its command asks, so a
/// prompt changed in the Executive is changed in the form too.
#[test]
fn each_items_prompt_is_one_the_executive_has() {
    const SOURCES: &str = concat!(include_str!("../chs.rs"), include_str!("../chs/groups.rs"), include_str!("../chs/show.rs"), include_str!("../ms.rs"));
    let d = Desktop::new("prompts");
    let mut term = crate::exec::term::Script::typing("");
    let s = Session::new(d.server.clone(), &mut term, "test".into(), true);
    for c in crate::exec::chs::COMMANDS.iter().chain(crate::exec::ms::COMMANDS) {
        let Some(mut form) = forms::of(&s, c) else { continue };
        form.more(&s, vec![Filled { id: 0, value: Value::Choice(Some(1)) }]);
        for p in form.prompts() {
            let known = crate::chs::workstation::Workaround::ALL.iter().any(|w| w.name() == p) || ["Member", "Moderator"].contains(&p);
            assert!(known || SOURCES.contains(&format!("\"{}", p.replace('"', "\\\""))), "{}: {p}", c.words);
        }
    }
}

/// Rule: prompts asked again are answered by the form's items in turn.
#[test]
fn add_mailboxes_takes_both_mail_services_from_the_form() {
    use crate::chs::property::MAIL_SERVICE;
    let d = Desktop::new("mailboxes");
    let _ = d.server.run_service(Service::Mail);
    let far = d.name("Far");
    d.server.chs.create_object(&far).unwrap();
    d.server.chs.set_item(&far, MAIL_SERVICE, &crate::chs::string_item("Far mail")).unwrap();
    let c = d.x.connect(from(), crate::xns::salient::Caller::GlobalView).unwrap();
    let d = Desktop { handle: c.handle, ..d };
    d.ask(Ask::Logon { user: d.name(ADMIN), password: "fence".into() });
    d.ask(Ask::Service(c.services.iter().position(|s| s.kind == "Mail Service").unwrap()));
    d.execute("Enable");
    assert_eq!(labels(&d.execute("Add Mailboxes")), ["Mailbox Name"]);
    let who = name(0, d.name(ADMIN));
    let more = d.ask(Ask::Special(Filled { id: 0, value: who.value.clone() }));
    assert_eq!(labels(&more), ["Primary Mail Service", "Secondary Mail Service"]);
    let here = Name::parse(&d.server.name(), &d.server.chs.default);
    d.start(vec![who, name(1, here.clone()), name(2, far.clone())]);
    let servers = crate::mail::registration::servers_of(&d.server.chs, &d.name(ADMIN));
    assert_eq!(servers.iter().map(ToString::to_string).collect::<Vec<_>>(), [here.to_string(), far.to_string()]);
}

/// Rule: a command without a form of Xerox's asks one item at a time.
#[test]
fn a_command_without_a_form_asks_its_questions_as_items() {
    let d = Desktop::new("asks");
    let sections = d.execute("Change Profile");
    assert_eq!(labels(&sections), ["Section to be changed"]);
    let entries = d.ask(choose(&sections, "Server"));
    assert_eq!(labels(&entries), ["Entry to be changed"]);
    let value = d.ask(choose(&entries, "Management Viewers"));
    assert_eq!(labels(&value), ["Management Viewers"]);
    let Told::Page { items, .. } = &value else { panic!("{value:?}") };
    let entries = d.ask(Ask::Special(text(items[0].id, "Everyone")));
    let sections = d.ask(choose(&entries, "None"));
    assert_eq!(d.ask(choose(&sections, "None")), Told::Done(Code::Normal));
    assert_eq!(d.server.profile("Server", "Management Viewers"), "Everyone");
}

#[test]
fn cancel_ends_a_command_that_waits_for_an_answer() {
    let d = Desktop::new("cancel");
    d.execute("Change Profile");
    assert_eq!(d.ask(Ask::Cancel), Told::Done(Code::Normal));
    assert_eq!(labels(&d.execute("Change Profile")), ["Section to be changed"]);
}

/// Rule: an Executive answers only the machine it was opened from.
#[test]
fn another_machine_cannot_use_an_open_executive() {
    let d = Desktop::new("other");
    let other = Addr { host: [2, 0, 0xaa, 0, 0, 8], ..from() };
    assert!(matches!(d.x.ask(other, d.handle, Ask::Commands), Err(Code::NoExecutive)));
    assert_eq!(d.x.destroy(other, d.handle), Code::NoExecutive);
    assert_eq!(d.x.destroy(from(), d.handle), Code::Normal);
    assert!(matches!(d.x.ask(from(), d.handle, Ask::Commands), Err(Code::NoExecutive)));
}

/// Rule: every command SDS 14 has a help text for says what it does under
/// [?]: the server's own and those of the Clearinghouse, Mail and Print
/// Services.
#[test]
fn every_server_clearinghouse_mail_and_print_command_has_help() {
    use crate::exec::{chs, commands, ms, ps, sds};
    let tables = [commands::ALL, sds::COMMANDS, chs::COMMANDS, ms::COMMANDS, ps::COMMANDS];
    let silent: Vec<&str> = tables.into_iter().flatten().filter(|c| about::about(c.service(), c.words).is_empty()).map(|c| c.words).collect();
    assert!(silent.is_empty(), "{silent:?}");
}
