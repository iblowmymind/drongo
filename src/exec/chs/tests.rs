use super::super::term::Script;
use super::super::Session;
use crate::prefix::Prefix;
use crate::server::Server;
use std::sync::Arc;

fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-chs-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    Server::start(p).unwrap()
}

fn session(srv: &Arc<Server>, keys: &str) -> String {
    let mut t = Script::typing(keys);
    {
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), true);
        s.run();
    }
    let mut out = String::new();
    for c in t.out.chars() {
        if c == '\x08' {
            out.pop();
        } else {
            out.push(c);
        }
    }
    out
}

/// Genesis: the first user, made a domain administrator, ends Genesis.
const GENESIS: &str = "clearinghouse\r\
    add user\rTom\rSawyer\rfence\rSystem Administrator\r\r\ry\rn\r\
    change domain access\rDrongo:Xerox\rTom Sawyer\ry\r";

#[test]
fn genesis_adds_the_first_user_and_domain_access_then_logon_and_enable_work() {
    let srv = server("genesis");
    assert!(srv.genesis());
    let out = session(&srv, GENESIS);
    assert!(out.contains("Done.  Tom Sawyer:Drongo:Xerox (User) added."), "{out}");
    assert!(out.contains("Done. Tom Sawyer:Drongo:Xerox granted Admin access to Drongo:Xerox."), "{out}");
    assert!(!srv.genesis());
    // Out of Genesis, an administrator's command is refused until Enable.
    // Add User isn't there to be typed: SPACE and RETURN flash a "?" and
    // the line stays.
    let out = session(&srv, "clearinghouse\radd user\r");
    assert!(out.ends_with("CHS>adduser") && !out.contains("First Name"), "{out}");
    let out = session(&srv, "logon\rTom Sawyer\rfence\renable\rclearinghouse\rshow user\rTom Sawyer\r");
    assert!(out.contains("CHS!Show user"), "{out}");
    assert!(out.contains("Full name: Tom Sawyer:Drongo:Xerox\nDescription: System Administrator"), "{out}");
}

#[test]
fn a_new_domain_in_a_new_organization_is_confirmed_twice_and_listed() {
    let srv = server("domain");
    let out = session(&srv, &format!("{GENESIS}logon\rTom Sawyer\rfence\renable\radd domain\rSales:Acme\ry\ry\rlist domains\r*:Acme\r"));
    assert!(out.contains("Organization Acme does not exist.\nCreating new Organization Acme on this CHS. Confirm? (Y/N): "), "{out}");
    assert!(out.contains("Domain Sales:Acme does not exist.\nCreating new Domain Sales:Acme on this CHS. Confirm? (Y/N): "), "{out}");
    assert!(out.contains("Pattern:  *:Acme\nSales:Acme\n"), "{out}");
}

#[test]
fn groups_take_members_and_a_user_may_change_only_their_own_password() {
    let srv = server("group");
    let keys = format!(
        "{GENESIS}logon\rTom Sawyer\rfence\renable\r\
         add user\rJohn\rSmith\rsecret\r\r\r\ry\rn\r\
         add group\rSysAdmin\rAdministrators\r\
         add member\rSysAdmin\rJohn Smith\rn\r\
         list members\rSysAdmin\r\
         logoff\rlogon\rJohn Smith\rsecret\r\
         change password\rTom Sawyer\r\
         change password\r\rnewpw\ry\r"
    );
    let out = session(&srv, &keys);
    assert!(out.contains("Done. SysAdmin:Drongo:Xerox (Group) added."), "{out}");
    assert!(out.contains("Done. John Smith:Drongo:Xerox added to SysAdmin:Drongo:Xerox."), "{out}");
    assert!(out.contains("Group:  SysAdmin\nJohn Smith:Drongo:Xerox\n"), "{out}");
    assert!(out.contains("Problem: You must be a Domain Administrator to change passwords other than your own."), "{out}");
    assert!(out.contains("Changing User: John Smith:Drongo:Xerox.\nPassword:  *****\nConfirm new password? (Y/N):  y\nDone. Password changed."), "{out}");
    assert!(srv.logon("John Smith", "newpw").is_ok());
}

#[test]
fn an_alias_stands_for_its_user_until_deleted() {
    let srv = server("alias");
    let keys = format!(
        "{GENESIS}logon\rTom Sawyer\rfence\renable\r\
         add alias\rTom Sawyer\rTS\rn\r\
         show user\rTS\r\
         delete alias\rTS\ry\r\
         show user\rTS\r"
    );
    let out = session(&srv, &keys);
    assert!(out.contains("Adding alias for Tom Sawyer\nNew alias to be added:  TS\nDone. TS:Drongo:Xerox now stands for Tom Sawyer:Drongo:Xerox."), "{out}");
    assert!(out.contains("Alias: TS:Drongo:Xerox"), "{out}");
    assert!(out.contains("Deleting alias TS, which stands for Tom Sawyer:Drongo:Xerox.\nConfirm? (Y/N):  y\nDone."), "{out}");
    assert!(out.contains("TS:Drongo:Xerox is not registered."), "{out}");
}

#[test]
fn a_printer_that_cannot_register_itself_is_added_after_enable_manual_registration() {
    let srv = server("manual");
    let out = session(
        &srv,
        &format!("{GENESIS}logon\rTom Sawyer\rfence\renable\renable manual registration\radd print service\rBig 9700\rThe 9700 in Building 1\r1-034\r2-852-126-854\ry\rshow print service\rBig 9700\r"),
    );
    assert!(out.contains("Done.  Big 9700:Drongo:Xerox (Print Service) added."), "{out}");
    assert!(out.contains("Full Name: Big 9700:Drongo:Xerox\nDescription: The 9700 in Building 1\nNetwork Number: 1-034\nProcessor Number: 2-852-126-854\n"), "{out}");
    // Each manual registration needs its own Enable Manual Registration.
    let out = session(&srv, "logon\rTom Sawyer\rfence\renable\rclearinghouse\rchange print service\r");
    assert!(out.ends_with("printservice") && !out.contains("Name:"), "{out}");
    let out = session(&srv, "logon\rTom Sawyer\rfence\renable\rclearinghouse\renable manual registration\rchange print service\rBig 9700\r\r\r2-852-126-855\ry\r");
    assert!(out.contains("Description:  The 9700 in Building 1") && out.contains("Done.  Big 9700:Drongo:Xerox (Print Service) changed."), "{out}");
}

#[test]
fn backup_keeps_the_database_in_the_clearinghouse_drawer_and_restore_brings_it_back() {
    let srv = server("backup");
    let vol = srv.fs.volumes().unwrap()[0].name.clone();
    let out = session(&srv, &format!("{GENESIS}logon\rTom Sawyer\rfence\renable\rbackup\r\r"));
    assert!(out.contains("Opening connection to File Service ... Failed!  No \"Clearinghouse\" file drawer.\nCould not complete backup."), "{out}");
    srv.fs.add_drawer(&vol, "Clearinghouse", "", 0).unwrap();
    let out = session(&srv, "logon\rTom Sawyer\rfence\renable\rclearinghouse\rbackup\r\rbackup\r\rbackup\r\r");
    assert_eq!(out.matches("Storing this database on the File Service ... Done\nDatabase backed up.").count(), 3, "{out}");
    let kept = std::fs::read_dir(srv.fs.drawer_dir(&vol, "Clearinghouse")).unwrap().flatten().filter(|e| !e.file_name().to_string_lossy().starts_with('.')).count();
    assert_eq!(kept, 2, "two versions are kept");
    let out = session(&srv, "logon\rTom Sawyer\rfence\renable\rclearinghouse\radd group\rCrew\rThe crew\rdisable\rrestore\r\r\r");
    assert!(out.contains("Retrieving database from the File Service ... Done\nRestarting the Clearinghouse Service with the new database.\nDatabase restored."), "{out}");
    let crew = crate::chs::Name::new("Crew", "Drongo", "Xerox");
    assert!(srv.chs.distinguished(&crew).is_none(), "the group added after the backup is gone");
    assert!(srv.chs.check_password(&crate::chs::Name::new("Tom Sawyer", "Drongo", "Xerox"), "fence"), "the user and password are back");
}

/// Rule: a server registers itself with the server property (10024) and
/// its description, without salientServer (10066) so GVX opens Services 11.2
/// executive icons over GAP rather than calling unimplemented Salient Courier
/// program 1420; List Servers still finds it.
#[test]
fn a_server_registers_as_a_server_with_its_description_and_list_servers_finds_it() {
    let d = std::env::temp_dir().join(format!("drongo-chs-servers-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    p.set("Server", "Server Description", "Building 35 server").unwrap();
    let srv = Server::start(p).unwrap();
    let me = crate::chs::Name::parse(&srv.name(), &crate::chs::Name::default());
    let (_, item) = srv.chs.retrieve_item(&me, crate::chs::property::SERVER).expect("registered as a server");
    assert_eq!(item, crate::chs::string_item("Building 35 server"));
    assert!(srv.chs.retrieve_item(&me, crate::chs::property::SALIENT_SERVER).is_err(), "not registered as a Salient server");
    // A stale SALIENT_SERVER entry left in an existing DB is removed on re-register.
    srv.chs.set_item(&me, crate::chs::property::SALIENT_SERVER, &crate::chs::string_item("SalientServer")).unwrap();
    crate::xns::register(&srv.chs, &me, crate::xns::idp::Addr { net: [0; 4], host: [0; 6], socket: 0 }, crate::xns::Offered::default(), "desc", "Building 35 server").unwrap();
    assert!(srv.chs.retrieve_item(&me, crate::chs::property::SALIENT_SERVER).is_err(), "stale Salient property removed");
    let out = session(&srv, "clearinghouse\rlist servers\r\r");
    assert!(out.contains(&me.object), "{out}");
}

#[test]
fn stop_server_asks_first_and_only_stops_a_server_its_program_can_stop() {
    let srv = server("stop");
    let enabled = format!("{GENESIS}logon\rTom Sawyer\rfence\renable\r");
    let out = session(&srv, &format!("{enabled}stop server\r"));
    assert!(out.contains("This server is stopped from the program that runs it."), "{out}");
    assert!(!srv.stop_requested());
    srv.allow_stop();
    let out = session(&srv, "logon\rTom Sawyer\rfence\renable\rstop server\rn\r");
    assert!(out.contains("Stop the server and end every session on it?"), "{out}");
    assert!(!srv.stop_requested(), "No leaves it running");
    let out = session(&srv, "logon\rTom Sawyer\rfence\renable\rstop server\ry\r");
    assert!(out.contains("Stopping server."), "{out}");
    assert!(srv.stop_requested());
}

/// SDS 14 GVDS `ChSvcDatabase.AddOrgAndDomainToDatabase`: the user who
/// adds an organization and domain becomes an administrator of both. SDS
/// asks for an organization password first; Drongo deliberately asks for
/// none (owner's instruction).
#[test]
fn the_creator_of_a_new_organization_administers_it_and_no_password_is_asked() {
    let srv = server("orgadmin");
    let out = session(&srv, &format!("{GENESIS}logon\rTom Sawyer\rfence\renable\radd domain\rSales:Acme\ry\ry\r"));
    assert!(!out.to_lowercase().contains("password for creating"), "{out}");
    assert!(!out.contains("Illegal Password"), "{out}");
    assert!(srv.chs.organization_exists("Acme"), "any answer creates the organization");
    let tom = crate::chs::Name::new("Tom Sawyer", "Drongo", "Xerox");
    assert!(srv.chs.acl(&crate::chs::Scope::Organization("Acme".into()), crate::chs::AccessList::Administrators).unwrap().iter().any(|n| n.same(&tom)), "the creator administers the new organization");
    assert!(srv.chs.acl(&crate::chs::Scope::Domain("Acme".into(), "Sales".into()), crate::chs::AccessList::Administrators).unwrap().iter().any(|n| n.same(&tom)), "and the new domain");
}

#[test]
fn a_name_with_a_refused_character_is_asked_for_again() {
    // Services 11.2 `ChSvcQueries` entries 6 and 7: controls, `[ ] < > # , ;`,
    // `*` outside a pattern's first part and `:` in a first or last name
    // give text 96 and the question again.
    let srv = server("badchars");
    let out = session(&srv, "clearinghouse\radd user\rTom#\rTom\rSaw:yer\rSawyer\rfence\r\r\r\ry\rn\r");
    let refused = "Name may not contain any of these characters:  * [ ] < > # , ; :";
    assert!(out.contains(&format!("Tom#\n{refused}\nFirst Name")), "{out}");
    assert!(out.contains(&format!("Saw:yer\n{refused}\nLast Name")), "{out}");
    assert!(out.contains("Done.  Tom Sawyer:Drongo:Xerox (User) added."), "{out}");
    let out = session(&srv, "clearinghouse\rlist users\r*:Dr*ngo\r*\r");
    assert!(out.contains(&format!("*:Dr*ngo\n{refused}\nPattern")), "{out}");
    assert!(super::legal_name("Tom Sawyer:Drongo:Xerox", super::Typed::Name));
    assert!(!super::legal_name("T*m", super::Typed::Name));
    assert!(super::legal_name("T*m:Drongo", super::Typed::Pattern));
    assert!(!super::legal_name("Tom\u{7}", super::Typed::Pattern));
}

#[test]
fn change_workstation_keeps_its_processor_number_and_workarounds() {
    let srv = server("workstation");
    session(&srv, GENESIS);
    crate::xns::add_workstation(&srv.chs, &crate::chs::Name::parse("Dolphin", &srv.chs.default), "Lab 1100").unwrap();
    let on = "logon\rTom Sawyer\rfence\renable\rclearinghouse\r";
    let out = session(&srv, &format!("{on}change workstation\rDolphin\r20605\ry\rshow workstation\rDolphin\r"));
    assert!(out.contains("Done.  Dolphin:Drongo:Xerox (Workstation) changed."), "{out}");
    let shown = out.rsplit("Full Name: ").next().unwrap();
    assert!(shown.contains("Lab 1100") && shown.contains(&format!("Processor Number: {}", crate::exec::format::processor([0, 0, 0, 0, 0x50, 0x7d]))) && shown.contains("Workaround: Hide Clearinghouse"), "{out}");
}
