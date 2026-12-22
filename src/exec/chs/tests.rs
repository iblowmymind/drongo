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
    assert!(out.contains("Full Name: Tom Sawyer:Drongo:Xerox\nDescription: System Administrator"), "{out}");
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
    assert!(out.contains("Done.  SysAdmin:Drongo:Xerox (Group) added."), "{out}");
    assert!(out.contains("Done.  John Smith:Drongo:Xerox added to SysAdmin:Drongo:Xerox."), "{out}");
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
    assert!(out.contains("Adding Alias for Tom Sawyer\nNew alias to be added:  TS\nDone.  TS:Drongo:Xerox now stands for Tom Sawyer:Drongo:Xerox."), "{out}");
    assert!(out.contains("Alias: TS:Drongo:Xerox"), "{out}");
    assert!(out.contains("Deleting alias TS, which stands for Tom Sawyer:Drongo:Xerox.\nConfirm? (Y/N):  y\nDone.\n"), "{out}");
    assert!(out.contains("Warning:  No User named TS:Drongo:Xerox is registered."), "{out}");
}

#[test]
fn a_printer_that_cannot_register_itself_is_added_after_enable_manual_registration() {
    let srv = server("manual");
    let out = session(
        &srv,
        &format!("{GENESIS}logon\rTom Sawyer\rfence\renable\renable manual registration\radd print service\rBig 9700\r1-034\r2-852-126-854\rThe 9700 in Building 1\ry\rn\rshow print service\rBig 9700\r"),
    );
    assert!(out.contains("Done.  Big 9700:Drongo:Xerox (Print Service) added."), "{out}");
    assert!(out.contains("Full Name: Big 9700:Drongo:Xerox\nDescription: The 9700 in Building 1\nNetwork Number: 1-034\nProcessor Number: 2-852-126-854\n"), "{out}");
    // Each manual registration needs its own Enable Manual Registration.
    assert!(out.contains("CHS!Enable Manual registration\nWarning:  Use only according to instructions.\n"), "{out}");
    let out = session(&srv, "logon\rTom Sawyer\rfence\renable\rclearinghouse\rchange print service\r");
    assert!(out.ends_with("printservice") && !out.contains("Name:"), "{out}");
    let out = session(&srv, "logon\rTom Sawyer\rfence\renable\rclearinghouse\renable manual registration\rchange print service\rBig 9700\r\r2-852-126-855\r\ry\r");
    assert!(out.contains("Description:  The 9700 in Building 1") && out.contains("Done.  Big 9700:Drongo:Xerox (Print Service) changed."), "{out}");
    // Any other kind of service is registered the same way.
    let out = session(&srv, "logon\rTom Sawyer\rfence\renable\rclearinghouse\renable manual registration\radd gateway service\rX25\r1\r5\rTo the world\ry\rn\rlist gateway services\r\r");
    assert!(out.contains("Done.  X25:Drongo:Xerox (Gateway Service) added.") && out.contains("X25:Drongo:Xerox, To the world\n"), "{out}");
}

#[test]
fn backup_keeps_the_database_in_the_clearinghouse_drawer_and_restore_brings_it_back() {
    let srv = server("backup");
    let vol = srv.fs.volumes().unwrap()[0].name.clone();
    let out = session(&srv, &format!("{GENESIS}logon\rTom Sawyer\rfence\renable\rbackup\r\r"));
    assert!(out.contains("Opening connection to File Service ... Failed!  No \"Clearinghouse\" file drawer.\nCHS!"), "{out}");
    srv.fs.add_drawer(&vol, "Clearinghouse", "", 0).unwrap();
    let out = session(&srv, "logon\rTom Sawyer\rfence\renable\rclearinghouse\rbackup\r\rbackup\r\rbackup\r\r");
    assert_eq!(out.matches("Storing this database on the File Service ... Done\nDatabase backed up.").count(), 3, "{out}");
    let kept = std::fs::read_dir(srv.fs.drawer_dir(&vol, "Clearinghouse")).unwrap().flatten().filter(|e| !e.file_name().to_string_lossy().starts_with('.')).count();
    assert_eq!(kept, 1, "only the last one is kept");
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
    let srv = server("workarounds");
    session(&srv, GENESIS);
    crate::xns::add_workstation(&srv.chs, &crate::chs::Name::parse("Dolphin", &srv.chs.default), "Lab 1100").unwrap();
    let on = "logon\rTom Sawyer\rfence\renable\rclearinghouse\r";
    let out = session(&srv, &format!("{on}change workstation\rDolphin\r1-034\r20605\r\ry\rn\ry\rshow workstation\rDolphin\r"));
    assert!(out.contains("Done.  Dolphin:Drongo:Xerox (Workstation) changed."), "{out}");
    let shown = out.rsplit("Full Name: ").next().unwrap();
    assert!(shown.contains("Lab 1100") && shown.contains(&format!("Processor Number: {}", crate::exec::format::processor([0, 0, 0, 0, 0x50, 0x7d]))) && shown.contains("Workaround: Hide Clearinghouse") && !shown.contains("Fix Color Canvas"), "{out}");
}

/// Genesis, then Tom Sawyer logged on and enabled.
const ENABLED: &str = "logon\rTom Sawyer\rfence\renable\r";

#[test]
fn a_group_has_moderators_only_while_it_is_moderated() {
    let srv = server("moderators");
    let out = session(
        &srv,
        &format!(
            "{GENESIS}{ENABLED}add group\rCrew\rThe crew\r\
             add moderator\rCrew\r\
             change group moderation\rCrew\ry\ry\r\
             add moderator\rCrew\rTom Sawyer\rn\r\
             list moderators\rCrew\r\
             show group\rCrew\r\
             delete moderator\rCrew\rTom Sawyer\ry\r\
             list moderators\rCrew\r\
             change group moderation\rCrew\rn\ry\r\
             list moderators\rCrew\r"
        ),
    );
    assert_eq!(out.matches("Warning:  Group named Crew:Drongo:Xerox is not moderated.").count(), 2, "{out}");
    assert_eq!(out.matches("Done. Group moderation changed.").count(), 2, "{out}");
    assert!(out.contains("Done.  Tom Sawyer:Drongo:Xerox added to Crew:Drongo:Xerox moderators list."), "{out}");
    assert!(out.contains("Group:  Crew\nTom Sawyer:Drongo:Xerox\n"), "{out}");
    assert!(out.contains("Full Name: Crew:Drongo:Xerox\nDescription: The crew\nAccess List - moderators:\nAccess List - members:\n"), "{out}");
    assert!(out.contains("Crew:Drongo:Xerox has no moderators."), "{out}");
}

#[test]
fn a_group_command_refuses_an_object_that_is_not_a_group() {
    let srv = server("notgroup");
    let out = session(&srv, &format!("{GENESIS}{ENABLED}add member\rTom Sawyer\rshow group\rNobody\r"));
    assert!(out.contains("Warning:  No Group named Tom Sawyer:Drongo:Xerox is registered."), "{out}");
    assert!(out.contains("Warning:  No Group named Nobody:Drongo:Xerox is registered."), "{out}");
}

#[test]
fn a_member_is_deleted_as_typed_even_when_the_name_has_become_an_alias() {
    let srv = server("staleMember");
    let out = session(
        &srv,
        &format!(
            "{GENESIS}{ENABLED}add group\rCrew\r\r\
             add member\rCrew\rTS\ry\rTS\rn\r\
             add alias\rTom Sawyer\rTS\rn\r\
             delete member\rCrew\rTS\ry\r\
             list members\rCrew\r"
        ),
    );
    assert_eq!(out.matches("Done.  TS:Drongo:Xerox added to Crew:Drongo:Xerox.").count(), 2, "adding twice is done both times: {out}");
    assert!(out.contains("Deleting TS:Drongo:Xerox from Crew:Drongo:Xerox."), "{out}");
    assert!(out.contains("Crew:Drongo:Xerox has no members."), "{out}");
}

#[test]
fn group_access_is_shown_by_name_with_the_access_each_has() {
    let srv = server("groupaccess");
    let out = session(
        &srv,
        &format!(
            "{GENESIS}{ENABLED}add group\rCrew\r\r\
             change group access\rCrew\rTom Sawyer\ry\ry\ry\r*\rn\ry\rn\r\
             show group access\rCrew\r\
             change group access\rCrew\r*\rn\ry\rn\r"
        ),
    );
    assert!(out.contains("Access List:\n        Tom Sawyer:Drongo:Xerox\n                Admin access, Self access\n        *:Drongo:Xerox\n                Self access\n"), "{out}");
    assert!(out.contains("Warning: Access list was not changed."), "{out}");
}

#[test]
fn an_administrator_cannot_be_the_one_to_take_themselves_off_nor_leave_an_organization_without_any() {
    let srv = server("lastadmin");
    let gone = crate::chs::Name::new("Gone", "Drongo", "Xerox");
    let out = session(&srv, &format!("{GENESIS}{ENABLED}change domain access\rDrongo:Xerox\rTom Sawyer\rn\r"));
    assert!(out.contains("Problem:  Cannot delete self from access list."), "{out}");
    let scope = crate::chs::Scope::Organization("Xerox".into());
    let tom = crate::chs::Name::new("Tom Sawyer", "Drongo", "Xerox");
    let list = crate::chs::AccessList::Administrators;
    let crew = crate::chs::Name::new("Crew", "Drongo", "Xerox");
    crate::xns::add_group(&srv.chs, &crew, "").unwrap();
    srv.chs.add_member(&crew, crate::chs::property::MEMBERS, &tom).unwrap();
    srv.chs.set_acl(&scope, list, &tom, false).unwrap();
    srv.chs.set_acl(&scope, list, &crew, true).unwrap();
    let out = session(&srv, &format!("clearinghouse\r{ENABLED}change organization access\rXerox\rCrew\rn\r"));
    assert!(out.contains("Problem: You cannot delete the last administrator for an organization."), "{out}");
    // One no longer registered can be taken off.
    srv.chs.set_acl(&scope, list, &gone, true).unwrap();
    let out = session(&srv, &format!("clearinghouse\r{ENABLED}change organization access\rXerox\rGone\rn\r"));
    assert!(out.contains("Done. Gone:Drongo:Xerox revoked Admin access to ::Xerox."), "{out}");
}

#[test]
fn change_user_offers_what_the_user_has_and_waits_for_the_confirmation() {
    let srv = server("changeuser");
    let out = session(
        &srv,
        &format!(
            "{GENESIS}{ENABLED}add group\rCrew\r\rchange user\rCrew\r\r\
             change user\rTom Sawyer\rBoss\r\rn\r\
             change user\rTom Sawyer\r\rNowhere\ry\r\
             show user\rTom Sawyer\r"
        ),
    );
    assert!(out.contains("Warning:  No User named Crew:Drongo:Xerox is registered."), "{out}");
    assert_eq!(out.matches("(User) changed.").count(), 1, "one that is not confirmed is not: {out}");
    assert!(out.contains("Warning:  No File Service named Nowhere:Drongo:Xerox is registered."), "{out}");
    assert!(out.contains("Full Name: Tom Sawyer:Drongo:Xerox\nDescription: System Administrator\nHome File Service: Nowhere:Drongo:Xerox\n"), "{out}");
}

#[test]
fn a_new_name_that_is_an_alias_or_an_object_already_is_refused() {
    let srv = server("taken");
    let out = session(
        &srv,
        &format!(
            "{GENESIS}{ENABLED}add group\rCrew\r\r\
             add alias\rTom Sawyer\rCrew\rTS\rn\r\
             add workstation\rTS\r\radd group\rTom Sawyer\r\r\
             delete alias\rTom Sawyer\r\r"
        ),
    );
    assert!(out.contains("Crew:Drongo:Xerox is already a registered Group."), "{out}");
    assert!(out.contains("TS:Drongo:Xerox is already an alias for Tom Sawyer:Drongo:Xerox."), "{out}");
    assert!(out.contains("Tom Sawyer:Drongo:Xerox is already a registered User."), "{out}");
    assert!(out.contains("Warning:  No Alias named Tom Sawyer:Drongo:Xerox is registered."), "{out}");
}

#[test]
fn a_workstation_may_have_an_address_and_its_information_is_changed_and_shown() {
    let srv = server("workstation");
    let out = session(
        &srv,
        &format!(
            "{GENESIS}{ENABLED}add workstation\rPlain\r\r\ry\ry\r\
             Daisy\r1-034\r2-852-126-854\rBy the door\ry\rn\r\
             change workstation\rDaisy\r\r2-852-126-855\r\r\r\ry\r\
             show workstation\rDaisy\rlist workstations\r\r"
        ),
    );
    assert!(out.contains("Done.  Plain:Drongo:Xerox (Workstation) added."), "{out}");
    assert!(out.contains("Full Name: Daisy:Drongo:Xerox\nDescription: By the door\nNetwork Number: 1-034\nProcessor Number: 2-852-126-855\nSimple Authentication Supported: Yes\n"), "{out}");
    assert!(out.contains("\nDaisy:Drongo:Xerox, By the door\nPlain:Drongo:Xerox\n"), "{out}");
}

#[test]
fn a_port_and_a_host_are_shown_from_what_the_communication_service_registers() {
    use crate::chs::{property, string_item, Name};
    let srv = server("porthost");
    let port = Name::new("Line 1", "Drongo", "Xerox");
    srv.chs.create_object(&port).unwrap();
    srv.chs.set_item(&port, property::RS232C_PORT, &string_item("A line")).unwrap();
    // Not on a CIU, TTY Emulation, no preemption, line 1, dialer 0, half
    // duplex, no autodialer, 8 bits, terminal echo, XOn/XOff 21/23, 9600
    // bps, even, 1 stop bit, DTE, for everyone, 9600 bps valid.
    let mut data = vec![0, 6, 0, 1, 0, 1, 0, 3, 2, 1, 0o21, 0o23, 12, 2, 0, 0];
    data.extend(crate::chs::name_item(&Name::default()));
    data.extend([1, 12]);
    srv.chs.set_item(&port, property::RS232C_DATA, &data).unwrap();
    let host = Name::new("Big Blue", "Drongo", "Xerox");
    srv.chs.create_object(&host).unwrap();
    srv.chs.set_item(&host, property::IBM3270_HOST, &string_item("Payroll")).unwrap();
    let mut data = vec![1, 0, 1, 0, 0, 1, 2];
    data.extend(crate::chs::name_item(&Name::new("Clerks", "Drongo", "Xerox")));
    srv.chs.set_item(&host, property::IBM3270_HOST_DATA, &data).unwrap();
    let out = session(&srv, &format!("{GENESIS}{ENABLED}show rs232c port\rLine 1\rshow ibm 3270 host\rBig Blue\rlist gateway services\r\r"));
    let shown = "Full Name: Line 1:Drongo:Xerox\nDescription: A line\nCIU Port: No\nOwning Client Type: TTY Emulation\nPreemption Allowed: No\nLine Number: 1\nDialer Number: 0\n\
                 Duplexity: half duplex\nDialing Hardware: none\nCharacter Length: 8\nEchoing Location: Terminal\nXOn Flow Control: 21B\nXOff Flow Control: 23B\nLine Speed: 9600 bps\nParity: even\n\
                 Stop Bits: 1\nPort Acts As DCE: No\nAccess Control: \nValid Line Speeds: 9600 bps\n";
    assert!(out.replace("(More)", "").contains(shown), "{out}");
    assert!(out.contains("Controller Address: 0\nPorts On Controller: 1\nLink Type: SDLC\nLanguage: English (US)\nModel: Model2\nAccess Control: Clerks:Drongo:Xerox\n"), "{out}");
    assert!(out.contains("No Gateway Service has been registered."), "{out}");
    // Controllers under the later families' property come first.
    data[6] = 3;
    srv.chs.set_item(&host, property::FUJI_HOST_DATA, &data).unwrap();
    let out = session(&srv, &format!("clearinghouse\r{ENABLED}show ibm 3270 host\rBig Blue\r"));
    assert!(out.contains("Model: Model3\n"), "{out}");
    // Data that stops short is said to be, not half shown.
    srv.chs.set_item(&port, property::RS232C_DATA, &[0, 6, 0]).unwrap();
    let out = session(&srv, &format!("clearinghouse\r{ENABLED}show rs232c port\rLine 1\r"));
    assert!(out.contains("Code = [property 20001 is malformed]"), "{out}");
}

#[test]
fn an_organization_is_not_left_behind_when_its_first_domain_is_refused_or_cannot_be_made() {
    let srv = server("noorg");
    // Yes to the organization, No to the domain.
    let out = session(&srv, &format!("{GENESIS}{ENABLED}add domain\rSales:Acme\ry\rn\r"));
    assert!(out.contains("Creating new Domain Sales:Acme on this CHS. Confirm? (Y/N):  n\nCHS!"), "{out}");
    assert!(!srv.chs.organization_exists("Acme"), "{out}");
    // A domain name too long to be made.
    let long = "D".repeat(30);
    let out = session(&srv, &format!("clearinghouse\r{ENABLED}add domain\r{long}:Acme\ry\ry\r"));
    assert!(out.contains("Problem: Malformed Domain name"), "{out}");
    assert!(!srv.chs.organization_exists("Acme"), "{out}");
}

#[test]
fn a_user_who_is_not_confirmed_is_asked_for_again_with_the_home_file_service_kept() {
    let srv = server("notconfirmed");
    let out = session(
        &srv,
        "clearinghouse\radd user\rTom\rSawyer\rfence\rBoss\rFiles\r\rn\r\
         Huck\rFinn\rfence\r\r\r\ry\rn\r",
    );
    let users = srv.chs.list_objects(&crate::chs::Name::new("*", "Drongo", "Xerox"), crate::chs::property::USER).unwrap();
    assert_eq!(users, ["Huck Finn"], "{out}");
    assert_eq!(out.matches("\"Home\" File Service:  Files").count(), 2, "{out}");
}

#[test]
fn a_new_name_may_not_begin_or_end_with_a_blank() {
    use super::{refusal, Typed, REFUSED};
    assert_eq!(refusal("Crew Two", Typed::New), None);
    assert!(refusal(" Crew", Typed::New).is_some() && refusal("Crew :Drongo", Typed::New).is_some());
    assert_eq!(refusal("Cr*w", Typed::New), Some(REFUSED));
}

#[test]
fn a_member_may_be_everyone_in_a_domain_of_any_name() {
    let srv = server("everyone");
    let out = session(&srv, &format!("{GENESIS}{ENABLED}add group\rAll\r\radd member\rAll\r*:*\rn\rlist members\rAll\r"));
    assert!(out.contains("Group:  All\n*:*:Xerox\n"), "{out}");
}

#[test]
fn a_domain_and_an_organization_are_shown_with_who_administers_and_serves_them() {
    let srv = server("showdomain");
    let out = session(&srv, &format!("{GENESIS}{ENABLED}show domain\r\rshow domain\rNone\rshow organization\rNobody\r"));
    let served = format!("Served by CHSs:\n        {} (UP)\n", crate::chs::Name::parse(&srv.name(), &crate::chs::Name::default()).object);
    assert!(out.contains(&format!(" pages.\nAdministered by:\n        Tom Sawyer:Drongo:Xerox\n{served}")), "{out}");
    assert!(out.contains("Warning:  No Domain named None:Xerox is registered."), "{out}");
    assert!(out.contains("Warning:  No Organization named Nobody is registered."), "{out}");
}

#[test]
fn restore_says_why_it_failed_and_that_the_old_database_still_runs() {
    let srv = server("norestore");
    let vol = srv.fs.volumes().unwrap()[0].name.clone();
    srv.fs.add_drawer(&vol, "Clearinghouse", "", 0).unwrap();
    // A File Service nobody knows is asked for again.
    let out = session(&srv, &format!("{GENESIS}logon\rTom Sawyer\rfence\rrestore\rNowhere\r\rOther CHS\r"));
    assert!(out.contains("File Service:  Nowhere\nName not found.\nFile Service:  "), "{out}");
    let end = "Service name:  Other CHS\nOpening connection to File Service ... Done\nRetrieving database from the File Service ... \
               Failed!  No backed up database for this domain on given File Service.\nClearinghouse Service still running with old database.\n";
    assert!(out.contains(end), "{out}");
}

#[test]
fn a_problem_without_words_for_users_is_told_by_its_code() {
    use crate::chs::{ArgumentProblem, Error, Which};
    let e = Error::Argument(ArgumentProblem::IllegalProperty, Which::Second);
    assert_eq!(super::problem(&e), "Clearinghouse problem.  Code = [illegalPropertyID, second]");
}

/// The numbers are Services 11.2's own (`ChSvcTop` entries 43, 93, 40, 42,
/// 39 and 35 and the texts it registers them with).
#[test]
fn services_without_a_chentries_name_are_found_by_the_numbers_a_services_clearinghouse_uses() {
    let srv = server("numbers");
    let mut keys = "clearinghouse\r".to_string();
    let kinds = [
        (10026, "Boot Service"),
        (10028, "Output Service"),
        (10034, "PassThru Print Service"),
        (10035, "Communications Monitoring Service"),
        (10036, "Data Base Service"),
        (10015, "Teletex Gateway Service"),
    ];
    for (n, kind) in kinds {
        let object = srv.chs.create_object(&crate::chs::Name::new(&format!("One {n}"), "Drongo", "Xerox")).unwrap();
        srv.chs.set_item(&object, n, &crate::chs::string_item(kind)).unwrap();
        keys.push_str(&format!("list {kind}s\r\r"));
    }
    let out = session(&srv, &keys);
    for (n, kind) in kinds {
        assert!(out.contains(&format!("One {n}:Drongo:Xerox, {kind}\n")), "{kind}: {out}");
    }
}

#[test]
fn another_clearinghouse_without_a_name_is_asked_for_by_network_and_processor_number() {
    let srv = server("compare");
    let out = session(&srv, &format!("{GENESIS}{ENABLED}compare databases\r\rmine\r7\rnone\r0-000-000-009\r"));
    let asked = "Remote CHS name:  \n        Enter Remote CHS address:\nNetwork Number:  mine\nInvalid network number\nNetwork Number:  7\nProcessor Number:  none\nInvalid host number\nProcessor Number:  0-000-000-009\nComparing Databases.\nDatabase Compare Aborted.\n";
    assert!(out.contains(asked), "{out}");
}

#[test]
fn the_status_lists_the_domains_served_eight_blanks_in() {
    let srv = server("status");
    let out = session(&srv, &format!("{GENESIS}show status\r"));
    assert!(out.contains("\nDomains served:\n        CHServers:CHServers\n        Drongo:Xerox\nCHS>"), "{out}");
}
